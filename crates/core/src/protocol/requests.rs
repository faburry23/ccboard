//! The hub's answers to requests that read or write the store: notes, bookmarks,
//! layouts, settings, sessions, search, statistics, export, native actions.

use super::frames::{ClientFrame, MarkWire, ServerFrame};
use super::hub::{Inner, error, value};
use crate::export::redact::{Identity, Report, redact};
use crate::export::{Options, Transcript, default_name, render};
use crate::paths::now_secs;
use crate::store::search::{SearchOptions, history, search, sessions, stats};
use crate::store::{archive_dir, layouts, notes, settings};

impl Inner {
    /// Answer a request frame.
    pub(super) fn request(&mut self, id: u64, frame: ClientFrame) {
        let reply = match self.db.as_ref() {
            Some(_) => self.answer(id, frame),
            None if matches!(frame, ClientFrame::Shell { .. }) => self.answer(id, frame),
            None => Some(error(
                "no_store",
                "this server keeps no database (recording is off)",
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
                    text: notes::notes_get(self.db.as_ref()?, &sid).ok()?,
                    sub,
                }
            }
            ClientFrame::NotesSet { sub, text } => {
                let sid = sub_session(self, &sub)?;
                notes::notes_set(self.db.as_ref()?, &sid, &text).ok()?;
                ServerFrame::Notes { text, sub }
            }
            ClientFrame::MarksGet { sub } => {
                let sid = sub_session(self, &sub)?;
                self.marks_frame(sub, &sid)?
            }
            ClientFrame::MarksSet { sub, turns, marks } => {
                let sid = sub_session(self, &sub)?;
                let db = self.db.as_ref()?;
                match marks {
                    Some(marks) => {
                        let rows: Vec<_> = marks
                            .into_iter()
                            .map(|m| (m.turn, m.line, m.label))
                            .collect();
                        notes::replace_marks(db, &sid, &rows).ok()?
                    }
                    None => notes::set_marks(db, &sid, &turns).ok()?,
                }
                self.marks_frame(sub, &sid)?
            }
            ClientFrame::LayoutsList => ServerFrame::Layouts {
                names: layouts::list(self.db.as_ref()?).ok()?,
            },
            ClientFrame::LayoutGet { name } => {
                let tree = layouts::get(self.db.as_ref()?, &name)
                    .ok()?
                    .unwrap_or_default();
                ServerFrame::Layout { name, tree }
            }
            ClientFrame::LayoutPut { name, tree } => {
                layouts::put(self.db.as_ref()?, &name, &tree).ok()?;
                ServerFrame::Layout { name, tree }
            }
            ClientFrame::LayoutDelete { name } => {
                layouts::delete(self.db.as_ref()?, &name).ok()?;
                ServerFrame::Layouts {
                    names: layouts::list(self.db.as_ref()?).ok()?,
                }
            }
            ClientFrame::SettingsGet => ServerFrame::Settings {
                values: settings::get_all(self.db.as_ref()?).ok()?,
            },
            ClientFrame::SettingsPut { values } => {
                settings::put(self.db.as_ref()?, &values).ok()?;
                ServerFrame::Settings {
                    values: settings::get_all(self.db.as_ref()?).ok()?,
                }
            }
            ClientFrame::Sessions { query } => ServerFrame::Sessions {
                rows: value(&sessions(self.db.as_ref()?, query.as_deref(), 500).ok()?),
            },
            ClientFrame::Search { query, limit } => {
                let opts = SearchOptions {
                    limit: limit.unwrap_or(50).min(500),
                    ..SearchOptions::default()
                };
                ServerFrame::Search {
                    hits: value(&search(self.db.as_ref()?, &query, &opts).ok()?),
                }
            }
            ClientFrame::FileHistory { sub, path, limit } => {
                let own = sub_session(self, &sub);
                let rows = history(
                    self.db.as_ref()?,
                    Some(&path),
                    None,
                    own.as_deref(),
                    limit.unwrap_or(50).min(500),
                )
                .ok()?;
                ServerFrame::FileHistory {
                    sub,
                    path,
                    rows: value(&rows),
                }
            }
            ClientFrame::Stats { since, project } => ServerFrame::Stats {
                rows: value(&stats(self.db.as_ref()?, since, project.as_deref(), now_secs()).ok()?),
            },
            ClientFrame::Export {
                session,
                format,
                redact,
                full,
            } => self.export(&session, &format, redact, full),
            ClientFrame::Shell { action, args } => self.shell(&action, &args),
            _ => return None,
        })
    }

    /// The session's bookmarks: the turns, and each with its line and label.
    fn marks_frame(&self, sub: String, session_id: &str) -> Option<ServerFrame> {
        let marks = notes::marks(self.db.as_ref()?, session_id).ok()?;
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

    fn export(&self, session: &str, format: &str, redacted: bool, full: bool) -> ServerFrame {
        let path = archive_dir(&self.cfg.dirs.app).join(format!("{session}.jsonl"));
        let Ok(mut t) = Transcript::load(&path) else {
            return error(
                "no_session",
                &format!("no archived session {session:?}"),
                None,
            );
        };
        if let Some(db) = self.db.as_ref() {
            t.notes = notes::notes_get(db, session).unwrap_or_default();
            t.marks = notes::marks(db, session).unwrap_or_default();
        }
        let options = Options {
            full,
            ..Options::default()
        };
        let Some(mut content) = render(&t, format, &options) else {
            return error("bad_format", &format!("unknown format {format:?}"), None);
        };
        if redacted {
            content = redact(
                &content,
                &Identity::of_this_machine(),
                &mut Report::default(),
            );
        }
        ServerFrame::Export {
            session: session.into(),
            format: format.into(),
            name: default_name(session, format),
            content,
        }
    }

    fn shell(&self, action: &str, args: &serde_json::Value) -> ServerFrame {
        let s = |k: &str| {
            args.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        match action {
            "open_url" if s("url").starts_with("https://") || s("url").starts_with("http://") => {
                self.cfg.shell.open_url(&s("url"))
            }
            "notify" => {
                let turn = args.get("turn").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                self.cfg
                    .shell
                    .notify(&s("title"), &s("body"), &s("session"), turn);
            }
            "save" => {
                let _ = self
                    .cfg
                    .shell
                    .save_file(&s("name"), s("content").as_bytes());
            }
            _ => {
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
