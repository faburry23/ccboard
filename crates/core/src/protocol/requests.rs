//! The hub's answers to requests that read or write the store: notes, bookmarks,
//! layouts, settings, sessions, search, statistics, export, native actions.

use std::path::Path;

use super::frames::{ClientFrame, MarkWire, ServerFrame};
use super::hub::{Inner, error, safe_id, value};
use crate::export::redact::{Identity, Report};
use crate::export::{Options, Transcript, export_name, render, render_redacted};
use crate::paths::now_secs;
use crate::store::db::Connection;
use crate::store::search::{SearchOptions, days, history, search, sessions, stats};
use crate::store::{archive_dir, layouts, notes, settings};

/// A store call's result, with a failure written to the debug log (review.md B.1): the
/// request then gets no reply, as before, but the reason is no longer lost.
trait Logged<T> {
    fn logged(self) -> Option<T>;
}

impl<T, E: std::fmt::Display> Logged<T> for Result<T, E> {
    #[track_caller]
    fn logged(self) -> Option<T> {
        self.map_err(|e| {
            let at = std::panic::Location::caller();
            tracing::warn!(error = %e, at = %at, "store request failed");
        })
        .ok()
    }
}

/// The settings key prefix of a user pane's own settings (`pane:<id>`).
pub const PANE_SETTINGS: &str = "pane:";
/// The most a user pane's settings may hold.
pub const PANE_SETTINGS_MAX: usize = 64 * 1024;

impl Inner {
    /// Answer a request frame.
    pub(super) fn request(&mut self, id: u64, frame: ClientFrame) {
        let reply = match self.db.as_ref() {
            Some(_) => self.answer(id, frame),
            None if matches!(frame, ClientFrame::Shell { .. }) => self.answer(id, frame),
            None => Some(error(
                "no_store",
                "the database could not be opened (see the debug log)",
                None,
            )),
        };
        if let Some(reply) = reply {
            self.send(id, &reply);
        }
    }

    fn answer(&mut self, id: u64, frame: ClientFrame) -> Option<ServerFrame> {
        let sub_session = |inner: &Self, sub: &str| {
            inner
                .follower_for(id, sub)
                .map(|f| f.session().session_id.clone())
        };
        Some(match frame {
            ClientFrame::NotesGet { sub } => {
                let sid = sub_session(self, &sub)?;
                ServerFrame::Notes {
                    text: notes::notes_get(self.db.as_ref()?, &sid).logged()?,
                    sub,
                }
            }
            ClientFrame::NotesSet { sub, session, text } => {
                let sid = sub_session(self, &sub)?;
                if session != sid {
                    // typed for a session `sub` no longer follows (review PAN-1)
                    return Some(error(
                        "wrong_session",
                        "these notes are for another session",
                        Some(&sub),
                    ));
                }
                notes::notes_set(self.db.as_ref()?, &sid, &text).logged()?;
                ServerFrame::Notes { text, sub }
            }
            ClientFrame::MarksGet { sub } => {
                let sid = sub_session(self, &sub)?;
                self.marks_frame(sub, &sid)?
            }
            ClientFrame::MarksSet {
                sub,
                session,
                turns,
                marks,
            } => {
                let sid = sub_session(self, &sub)?;
                if session != sid {
                    // the list replaces every bookmark: made in a session `sub` no longer
                    // follows, it would wipe this one's (review PAN-27, as PAN-1 for notes)
                    return Some(error(
                        "wrong_session",
                        "these bookmarks are for another session",
                        Some(&sub),
                    ));
                }
                let db = self.db.as_ref()?;
                match marks {
                    Some(marks) => {
                        let rows: Vec<_> = marks
                            .into_iter()
                            .map(|m| (m.turn, m.line, m.label))
                            .collect();
                        notes::replace_marks(db, &sid, &rows).logged()?
                    }
                    None => notes::set_marks(db, &sid, &turns).logged()?,
                }
                self.marks_frame(sub, &sid)?
            }
            ClientFrame::LayoutsList => ServerFrame::Layouts {
                names: layouts::list(self.db.as_ref()?).logged()?,
            },
            ClientFrame::LayoutGet { name } => {
                let tree = layouts::get(self.db.as_ref()?, &name)
                    .logged()?
                    .unwrap_or_default();
                ServerFrame::Layout { name, tree }
            }
            ClientFrame::LayoutPut { name, tree } => {
                layouts::put(self.db.as_ref()?, &name, &tree).logged()?;
                ServerFrame::Layout { name, tree }
            }
            ClientFrame::LayoutDelete { name } => {
                layouts::delete(self.db.as_ref()?, &name).logged()?;
                ServerFrame::Layouts {
                    names: layouts::list(self.db.as_ref()?).logged()?,
                }
            }
            ClientFrame::SettingsGet => ServerFrame::Settings {
                values: settings::get_all(self.db.as_ref()?).logged()?,
            },
            ClientFrame::SettingsPut { values } => {
                // a user pane's settings are one value under `pane:<id>`, 64 KB at most
                let big = values.iter().find(|(k, v)| {
                    k.starts_with(PANE_SETTINGS) && v.to_string().len() > PANE_SETTINGS_MAX
                });
                if let Some((k, _)) = big {
                    return Some(error(
                        "too_big",
                        &format!("{k}: a pane's settings hold 64 KB at most"),
                        None,
                    ));
                }
                settings::put(self.db.as_ref()?, &values).logged()?;
                // the settings screen's Recording acts at once, as the tray's does (3.6)
                if let Some(on) = settings::recording_change(&values)
                    && on != self.cfg.record
                {
                    self.set_record(on);
                    // what it is now: `--no-record` keeps it off
                    self.cfg.shell.recording(self.cfg.record);
                }
                // and Launch at login, in the desktop app (review BRD-2)
                if let Some(on) = settings::launch_at_login_change(&values) {
                    self.cfg.shell.launch_at_login(on);
                }
                ServerFrame::Settings {
                    values: settings::get_all(self.db.as_ref()?).logged()?,
                }
            }
            ClientFrame::Sessions { query, day } => {
                // the local day, with the offset the day view used (phase 9.3c)
                let day = day.as_deref().map(|d| (d, local_offset()));
                let rows = sessions(self.db.as_ref()?, query.as_deref(), day, 500).logged()?;
                ServerFrame::Sessions { rows: value(&rows) }
            }
            ClientFrame::Days { since } => ServerFrame::Days {
                rows: value(
                    &days(
                        self.db.as_ref()?,
                        since.unwrap_or(366.0).max(1.0),
                        now_secs(),
                        local_offset(),
                    )
                    .logged()?,
                ),
            },
            ClientFrame::FileHistory { sub, path, limit } => {
                let own = sub_session(self, &sub);
                let rows = history(
                    self.db.as_ref()?,
                    Some(&path),
                    None,
                    own.as_deref(),
                    limit.unwrap_or(50).min(500),
                )
                .logged()?;
                ServerFrame::FileHistory {
                    sub,
                    path,
                    rows: value(&rows),
                }
            }
            ClientFrame::Approvals { sub, days } => {
                let found = settings::suggest(
                    self.db.as_ref()?,
                    Some(days.unwrap_or(30.0).max(0.0)),
                    now_secs(),
                )
                .logged()?;
                let rows: Vec<serde_json::Value> = found
                    .into_iter()
                    .map(|s| {
                        serde_json::json!({"rule": s.rule, "example": s.example,
                            "count": s.count, "last": s.last})
                    })
                    .collect();
                ServerFrame::Approvals {
                    sub,
                    rows: serde_json::Value::Array(rows),
                }
            }
            ClientFrame::Stats { since, project } => ServerFrame::Stats {
                rows: value(
                    &stats(self.db.as_ref()?, since, project.as_deref(), now_secs()).logged()?,
                ),
            },
            // `search` and `export` are answered in `Hub::receive`, off the lock (off_lock)
            ClientFrame::Shell { action, args } => self.shell(&action, &args),
            _ => return None,
        })
    }

    /// The session's bookmarks: the turns, and each with its line and label.
    fn marks_frame(&self, sub: String, session_id: &str) -> Option<ServerFrame> {
        let marks = notes::marks(self.db.as_ref()?, session_id).logged()?;
        let mut turns: Vec<i64> = marks.iter().map(|m| m.turn).collect();
        turns.dedup();
        let marks = marks
            .into_iter()
            .map(|m| MarkWire {
                turn: m.turn,
                line: m.line,
                label: m.label,
            })
            .collect();
        Some(ServerFrame::Marks { sub, turns, marks })
    }

    fn shell(&self, action: &str, args: &serde_json::Value) -> ServerFrame {
        let s = |k: &str| {
            args.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        match action {
            "open_url" if openable(&s("url")) => self.cfg.shell.open_url(&s("url")),
            "save" => {
                if let Err(e) = self
                    .cfg
                    .shell
                    .save_file(&s("name"), s("content").as_bytes())
                {
                    tracing::warn!(error = %e, "shell: saving a file failed");
                }
            }
            "page" => match page_op(args) {
                Some((id, op)) => self.cfg.shell.page(&id, op),
                None => return error("bad_shell", "refused page action", None),
            },
            _ => {
                tracing::debug!(action, "shell: unknown or refused action");
                return error(
                    "bad_shell",
                    &format!("unknown or refused action {action:?}"),
                    None,
                );
            }
        }
        ServerFrame::Pong
    }
}

/// A web page pane's action from its frame's args: `{id, op, url?, x?, y?, w?, h?}`. None
/// for a bad id, an unknown op, or an address that is not http or https.
fn page_op(args: &serde_json::Value) -> Option<(String, crate::shell::PageOp)> {
    use crate::shell::PageOp;
    let id = args.get("id")?.as_str()?;
    let good = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if id.is_empty() || id.len() > 40 || !id.chars().all(good) {
        return None;
    }
    let n = |k: &str| {
        args.get(k)
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
    };
    let op = match args.get("op")?.as_str()? {
        "show" => {
            let url = args.get("url")?.as_str()?;
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                return None;
            }
            PageOp::Show {
                url: url.to_string(),
                x: n("x")?,
                y: n("y")?,
                w: n("w")?.max(1.0),
                h: n("h")?.max(1.0),
            }
        }
        "hide" => PageOp::Hide,
        "close" => PageOp::Close,
        "back" => PageOp::Back,
        "reload" => PageOp::Reload,
        "close_all" => PageOp::CloseAll,
        _ => return None,
    };
    Some((id.to_string(), op))
}

impl Inner {
    /// A user pane's read-only SQL (step 8.1): only for a pane installed with the database
    /// accepted, on a read-only connection, with the limits of `ccboard query`.
    pub(super) fn pane_query(
        &self,
        pane: String,
        req: u64,
        sql: &str,
        params: &[String],
        limit: Option<usize>,
    ) -> ServerFrame {
        let answer = |result: serde_json::Value, error: Option<String>| ServerFrame::Query {
            pane: pane.clone(),
            req,
            result,
            error,
        };
        if !self.pane_may_query(&pane) {
            tracing::debug!(pane = %pane, "user pane query refused: no permission");
            return answer(
                serde_json::Value::Null,
                Some("this pane may not query the database (permissions.query)".into()),
            );
        }
        pane_answer(
            &crate::store::db_path(&self.cfg.dirs.app),
            pane,
            req,
            sql,
            params,
            limit,
        )
    }

    /// The pane may read the database: installed with the permission accepted, or the
    /// pane `ccboard pane dev` serves asking for it in its manifest (step 8.2).
    pub(super) fn pane_may_query(&self, pane: &str) -> bool {
        let dev_allows = self
            .dev_pane
            .as_deref()
            .and_then(|f| crate::panes::dev(f).ok())
            .is_some_and(|p| p.manifest.id == pane && p.accepted.query);
        dev_allows || crate::panes::get(&self.cfg.dirs.app, pane).is_some_and(|p| p.accepted.query)
    }
}

/// A permitted pane's SQL on a fresh read-only connection to the database at `path`: it
/// may run for seconds, so the hub calls it without its lock (review PRO-6 = STO-6).
pub(super) fn pane_answer(
    path: &std::path::Path,
    pane: String,
    req: u64,
    sql: &str,
    params: &[String],
    limit: Option<usize>,
) -> ServerFrame {
    let rows = crate::store::query::open_readonly(path)
        .map_err(|e| e.to_string())
        .and_then(|mut conn| {
            crate::store::query::query_readonly(&mut conn, sql, params, limit)
                .map_err(|e| e.to_string())
        });
    let (result, error) = match rows {
        Ok(rows) => (value(&rows), None),
        Err(e) => {
            tracing::debug!(pane = %pane, error = %e, "user pane query failed");
            (serde_json::Value::Null, Some(e))
        }
    };
    ServerFrame::Query {
        pane,
        req,
        result,
        error,
    }
}

/// The answer to `search` or `export`, `None` for any other frame. A search can scan the
/// whole index and an export reads and renders a whole archived log, so `Hub::receive`
/// calls this after dropping the lock, and it reads the store through a read-only
/// connection of its own (review PRO-21, as `pane_answer` for STO-6).
pub(super) fn off_lock(app: &Path, frame: ClientFrame) -> Option<ServerFrame> {
    if !matches!(
        frame,
        ClientFrame::Search { .. } | ClientFrame::Export { .. }
    ) {
        return None;
    }
    let conn = match crate::store::query::open_readonly(&crate::store::db_path(app)) {
        Ok(conn) => conn,
        Err(e) => {
            tracing::warn!(error = %e, "cannot open the database to read");
            return Some(error(
                "no_store",
                "the database could not be opened (see the debug log)",
                None,
            ));
        }
    };
    match frame {
        ClientFrame::Search { query, kind, limit } => {
            let mut opts = SearchOptions {
                limit: limit.unwrap_or(50).min(500),
                ..SearchOptions::default()
            };
            if let Some(kind) = kind {
                // an unknown kind finds nothing rather than everything
                opts.kinds = vec![kind];
            }
            Some(ServerFrame::Search {
                hits: value(&search(&conn, &query, &opts).logged()?),
            })
        }
        ClientFrame::Export {
            session,
            format,
            redact,
            full,
            turn,
        } => Some(export(app, &conn, &session, &format, redact, full, turn)),
        _ => None,
    }
}

fn export(
    app: &Path,
    db: &Connection,
    session: &str,
    format: &str,
    redacted: bool,
    full: bool,
    turn: Option<u32>,
) -> ServerFrame {
    // an id names a file inside the archive, as for `replay` (review PRO-7 = STO-9)
    let path = archive_dir(app).join(format!("{session}.jsonl"));
    let loaded = safe_id(session)
        .then(|| Transcript::load(&path).ok())
        .flatten();
    let Some(mut t) = loaded else {
        return error(
            "no_session",
            &format!("no archived session {session:?}"),
            None,
        );
    };
    t.notes = notes::notes_get(db, session).unwrap_or_default();
    t.marks = notes::marks(db, session).unwrap_or_default();
    let options = Options {
        full,
        turn,
        home: std::env::var("HOME").ok(),
        ..Options::default()
    };
    let content = if redacted {
        let who = Identity::of_this_machine();
        render_redacted(&t, format, &options, &who, &mut Report::default())
    } else {
        render(&t, format, &options)
    };
    let Some(content) = content else {
        return error("bad_format", &format!("unknown format {format:?}"), None);
    };
    ServerFrame::Export {
        session: session.into(),
        format: format.into(),
        name: export_name(session, format, turn),
        content,
    }
}

/// The machine's offset from UTC now: the local day of the day view (phase 9.3c). Read
/// here only; the store's functions take it as a parameter.
fn local_offset() -> chrono::FixedOffset {
    use chrono::Offset;
    chrono::Local::now().offset().fix()
}

/// The schemes `shell open_url` opens: the web, and the editors "open in editor" uses
/// (phase 9.4b). Nothing else, ever (no `file:`, no `javascript:`).
pub const OPEN_SCHEMES: [&str; 7] = [
    "http",
    "https",
    "vscode",
    "vscode-insiders",
    "cursor",
    "zed",
    "jetbrains",
];

fn openable(url: &str) -> bool {
    url.split_once("://")
        .is_some_and(|(scheme, rest)| !rest.is_empty() && OPEN_SCHEMES.contains(&scheme))
}
