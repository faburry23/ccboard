//! The indexer: turns one session's events into rows (PLAN 7.5). It keeps its own
//! derived state and writes only what changed since the last flush. Two feeders, one
//! code path: the recorder as it archives a live session, and [`index_file`] for an
//! archive (`reindex`, or a session whose archive grew while nothing recorded it).

use std::collections::BTreeSet;
use std::path::Path;

use rusqlite::{Connection, params};

use super::db::remove_session;
use crate::adapter::Adapter;
use crate::adapter::claude::ClaudeAdapter;
use crate::model::{Event, EventBody, SessionMeta};
use crate::state::diff::{diffs_for, is_file_change};
use crate::state::turns::normalize;
use crate::state::{Op, State};
use crate::watch::Watchers;

/// Characters of a prompt kept in the turns table (the prompts table has it all).
const PROMPT_CHARS: usize = 500;

/// Rows waiting for the next flush.
#[derive(Debug, Default)]
struct Pending {
    texts: Vec<(&'static str, u32, u64, String)>,
    findings: Vec<(u32, u64, crate::model::Finding)>,
    turns: BTreeSet<u32>,
    calls: BTreeSet<String>,
    files: BTreeSet<String>,
    tests: BTreeSet<String>,
}

/// Indexes one session as its events arrive.
pub struct Indexer {
    session_id: String,
    state: State,
    calls: std::collections::HashMap<String, crate::model::ToolCall>,
    pending: Pending,
    meta: SessionMeta,
    size: u64,
    archive: Option<String>,
}

impl Indexer {
    /// An indexer for one session.
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            state: State::default(),
            calls: std::collections::HashMap::new(),
            pending: Pending::default(),
            meta: SessionMeta::default(),
            size: 0,
            archive: None,
        }
    }

    /// Texts and findings waiting for the next flush.
    pub fn pending_rows(&self) -> usize {
        self.pending.texts.len() + self.pending.findings.len()
    }

    /// Where the session's archive is (for the sessions table).
    pub fn set_archive(&mut self, path: &Path) {
        self.archive = Some(path.to_string_lossy().into_owned());
    }

    /// Take in new events (findings included), the session's facts and the archive's size.
    pub fn feed(&mut self, events: &[Event], meta: &SessionMeta, size: u64) {
        self.meta = meta.clone();
        self.size = size;
        for e in events {
            self.texts(e);
            for delta in self.state.apply(e) {
                let Op::Upsert { key, .. } = &delta.op else {
                    continue;
                };
                let set = match delta.slice {
                    "turns" => {
                        self.pending.turns.insert(key.parse().unwrap_or(0));
                        continue;
                    }
                    "calls" => &mut self.pending.calls,
                    "files" => &mut self.pending.files,
                    "tests" => &mut self.pending.tests,
                    _ => continue,
                };
                set.insert(key.clone());
            }
        }
    }

    fn texts(&mut self, e: &Event) {
        let p = &mut self.pending;
        match &e.body {
            EventBody::UserPrompt(u) if !u.text.trim().is_empty() => {
                p.texts.push(("prompts", e.turn, e.seq, u.text.clone()))
            }
            EventBody::AssistantText(a)
                if a.r#final && !a.is_error && !a.text.trim().is_empty() =>
            {
                p.texts.push(("answers", e.turn, e.seq, a.text.clone()))
            }
            EventBody::ToolCall(c) => {
                self.calls.insert(c.id.clone(), c.clone());
                let command = c
                    .input
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if c.name == "Bash" && !command.is_empty() {
                    p.texts
                        .push(("commands", e.turn, e.seq, command.to_string()));
                }
            }
            EventBody::ToolResult(r) => {
                let Some(call) = self.calls.remove(&r.tool_use_id) else {
                    return;
                };
                if !r.is_error && is_file_change(&call, Some(r)) {
                    for d in diffs_for(&call, Some(r)) {
                        p.texts.push(("paths", e.turn, e.seq, normalize(&d.path)));
                    }
                }
            }
            EventBody::Finding(f) => p.findings.push((e.turn, e.seq, f.clone())),
            _ => {}
        }
    }

    /// Write what changed, in one transaction.
    pub fn flush(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        let tx = conn.unchecked_transaction()?;
        let pending = std::mem::take(&mut self.pending);
        let sid = self.session_id.as_str();
        for (kind, turn, seq, text) in &pending.texts {
            if *kind == "prompts" || *kind == "answers" {
                tx.execute(&format!("INSERT OR REPLACE INTO {kind}(session_id, turn, seq, text) VALUES (?1, ?2, ?3, ?4)"), params![sid, turn, seq, text])?;
            }
            tx.execute(
                &format!(
                    "INSERT INTO fts_{kind}(text, session_id, turn, seq) VALUES (?1, ?2, ?3, ?4)"
                ),
                params![text, sid, turn, seq],
            )?;
        }
        for (turn, seq, f) in &pending.findings {
            tx.execute(
                "INSERT INTO findings(session_id, turn, seq, kind, level, text, detail, call_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![sid, turn, seq, word(&f.kind), word(&f.level), f.text, f.detail, f.call_id],
            )?;
        }
        self.write_turns(&tx, &pending.turns)?;
        self.write_calls(&tx, &pending.calls)?;
        self.write_files(&tx, &pending.files)?;
        self.write_tests(&tx, &pending.tests)?;
        self.write_session(&tx)?;
        tx.commit()
    }

    fn write_turns(&self, tx: &Connection, turns: &BTreeSet<u32>) -> rusqlite::Result<()> {
        for t in turns.iter().filter_map(|n| self.state.turns.get(*n)) {
            let failed = match t.tests_ok {
                Some(false) => t.tests.as_deref().and_then(first_int),
                _ => None,
            };
            let prompt: String = t.prompt.chars().take(PROMPT_CHARS).collect();
            tx.execute(
                "INSERT OR REPLACE INTO turns(session_id, turn, prompt, started, duration_ms, commands, failed, edits, tools,
                 errors, tests_ok, tests_failed, output_tokens, cost) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![self.session_id, t.turn, prompt, t.start, t.duration_ms, t.commands, t.failed, t.edits, t.tools,
                        t.errors, t.tests_ok, failed, t.output_tokens, t.cost_usd],
            )?;
        }
        Ok(())
    }

    fn write_calls(&self, tx: &Connection, ids: &BTreeSet<String>) -> rusqlite::Result<()> {
        for c in ids.iter().filter_map(|id| self.state.calls.get(id)) {
            tx.execute(
                "INSERT OR REPLACE INTO calls(session_id, id, turn, seq, tool, summary, command, status, duration_ms,
                 exit_code, output_head, output_tail) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![self.session_id, c.id, c.turn, c.seq, c.name, c.summary, c.command, word(&c.status),
                        c.duration_ms, c.exit_code, c.output_head.join("\n"), c.output_tail.join("\n")],
            )?;
        }
        Ok(())
    }

    fn write_files(&self, tx: &Connection, paths: &BTreeSet<String>) -> rusqlite::Result<()> {
        for t in paths.iter().filter_map(|p| self.state.files.get(p)) {
            tx.execute(
                "INSERT OR REPLACE INTO files(session_id, path, reads, edits, by_command, created, last_turn)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![self.session_id, t.path, t.reads, t.edits, t.by_command, t.created, t.last_turn],
            )?;
            for v in &t.versions {
                tx.execute(
                    "INSERT OR REPLACE INTO file_versions(session_id, path, turn, seq, call_id, kind, added, removed, user_modified)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![self.session_id, t.path, v.turn, v.seq, v.call_id, word(&v.kind), v.added, v.removed, v.user_modified],
                )?;
            }
        }
        Ok(())
    }

    fn write_tests(&self, tx: &Connection, ids: &BTreeSet<String>) -> rusqlite::Result<()> {
        for r in self
            .state
            .tests
            .all()
            .iter()
            .filter(|r| ids.contains(&r.call_id))
        {
            tx.execute(
                "INSERT OR REPLACE INTO tests(session_id, call_id, turn, seq, framework, command, passed, failed, skipped,
                 errors, ok, failing) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![self.session_id, r.call_id, r.turn, r.seq, r.run.framework, r.command, r.run.passed, r.run.failed,
                        r.run.skipped, r.run.errors, r.ok, r.run.failing.join("\n")],
            )?;
        }
        Ok(())
    }

    fn write_session(&self, tx: &Connection) -> rusqlite::Result<()> {
        let m = &self.meta;
        let cost = self.state.cost.saved.as_ref().map(|s| s.total_usd);
        tx.execute(
            "INSERT OR REPLACE INTO sessions(id, project, title, claude_version, git_branch, started, last_update, size, turns,
             cost, archive) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![self.session_id, m.cwd, m.title, m.claude_version, m.git_branch, m.started, m.last, self.size as i64,
                    m.turns, cost, self.archive],
        )?;
        Ok(())
    }
}

/// A value's serde name ("danger", "ok", ...).
fn word<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s.to_lowercase(),
        _ => String::new(),
    }
}

fn first_int(text: &str) -> Option<i64> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// Every event of a log, the watchers' findings included (as the follower makes them),
/// and the session's facts.
pub fn parse_with_watchers(path: &Path) -> std::io::Result<(Vec<Event>, SessionMeta)> {
    let bytes = std::fs::read(path)?;
    let mut adapter = ClaudeAdapter::new();
    let mut watchers = Watchers::default();
    let mut events = Vec::new();
    for line in bytes.split_inclusive(|b| *b == b'\n') {
        let new = adapter.feed(line);
        let cwd = adapter.meta().cwd.clone();
        let findings = watchers.feed(&new, cwd.as_deref());
        events.extend(new);
        events.extend(findings);
    }
    Ok((events, adapter.meta().clone()))
}

/// Index one archive (or log) from scratch, unless its rows are current (same size).
/// True when it (re)indexed.
pub fn index_file(conn: &Connection, path: &Path, session_id: &str) -> rusqlite::Result<bool> {
    let Ok(size) = std::fs::metadata(path).map(|m| m.len()) else {
        return Ok(false);
    };
    let known: Option<i64> = conn
        .query_row(
            "SELECT size FROM sessions WHERE id = ?1",
            [session_id],
            |r| r.get(0),
        )
        .ok();
    if known == Some(size as i64) {
        return Ok(false);
    }
    remove_session(conn, session_id)?;
    let Ok((events, meta)) = parse_with_watchers(path) else {
        return Ok(false);
    };
    let mut indexer = Indexer::new(session_id);
    indexer.set_archive(path);
    indexer.feed(&events, &meta, size);
    indexer.flush(conn)?;
    Ok(true)
}

/// Index every archived session whose rows are missing or stale. Returns how many.
pub fn ensure(conn: &Connection, archive_dir: &Path) -> rusqlite::Result<usize> {
    let mut n = 0;
    for path in super::archive::archived_logs(archive_dir) {
        let id = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        n += usize::from(index_file(conn, &path, &id)?);
    }
    Ok(n)
}

/// Rebuild every archived session's rows from its archive (notes, bookmarks, layouts,
/// settings and approvals stay). Returns how many sessions were indexed.
pub fn reindex(conn: &Connection, archive_dir: &Path) -> rusqlite::Result<usize> {
    let ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM sessions")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    for id in ids {
        remove_session(conn, &id)?;
    }
    ensure(conn, archive_dir)
}
