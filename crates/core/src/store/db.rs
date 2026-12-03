//! The database: one SQLite file, WAL mode, schema with migrations (PLAN 7.5).
//!
//! The archive `.jsonl` files are the source of truth; everything here can be rebuilt
//! from them (`reindex`). The text tables exist so that scripts and user panes can
//! answer questions with plain SQL.

use std::path::Path;
use std::time::Duration;

pub use rusqlite::Connection;

/// The schema version this code writes. Each step in [`MIGRATIONS`] raises it by one.
pub const SCHEMA_VERSION: i64 = 1;

/// Migrations, in order; migration `i` takes the schema from version `i` to `i + 1`.
pub const MIGRATIONS: [&str; 1] = [r#"
CREATE TABLE sessions(
    id TEXT PRIMARY KEY, project TEXT, title TEXT, claude_version TEXT, git_branch TEXT,
    started TEXT, last_update TEXT, size INTEGER NOT NULL DEFAULT 0, turns INTEGER NOT NULL DEFAULT 0,
    cost REAL, archive TEXT);
CREATE TABLE turns(
    session_id TEXT NOT NULL, turn INTEGER NOT NULL, prompt TEXT, started TEXT, duration_ms INTEGER,
    commands INTEGER, failed INTEGER, edits INTEGER, tools INTEGER, errors INTEGER,
    tests_ok INTEGER, tests_failed INTEGER, output_tokens INTEGER, cost REAL,
    PRIMARY KEY(session_id, turn));
CREATE TABLE prompts(session_id TEXT NOT NULL, turn INTEGER, seq INTEGER, text TEXT, PRIMARY KEY(session_id, seq));
CREATE TABLE answers(session_id TEXT NOT NULL, turn INTEGER, seq INTEGER, text TEXT, PRIMARY KEY(session_id, seq));
CREATE TABLE calls(
    session_id TEXT NOT NULL, id TEXT NOT NULL, turn INTEGER, seq INTEGER, tool TEXT, summary TEXT, command TEXT,
    status TEXT, duration_ms INTEGER, exit_code INTEGER, output_head TEXT, output_tail TEXT,
    PRIMARY KEY(session_id, id));
CREATE TABLE files(
    session_id TEXT NOT NULL, path TEXT NOT NULL, reads INTEGER, edits INTEGER, by_command INTEGER,
    created INTEGER, last_turn INTEGER, PRIMARY KEY(session_id, path));
CREATE TABLE file_versions(
    session_id TEXT NOT NULL, path TEXT NOT NULL, turn INTEGER, seq INTEGER, call_id TEXT, kind TEXT,
    added INTEGER, removed INTEGER, user_modified INTEGER, PRIMARY KEY(session_id, path, call_id));
CREATE INDEX file_versions_path ON file_versions(path);
CREATE TABLE tests(
    session_id TEXT NOT NULL, call_id TEXT NOT NULL, turn INTEGER, seq INTEGER, framework TEXT, command TEXT,
    passed INTEGER, failed INTEGER, skipped INTEGER, errors INTEGER, ok INTEGER, failing TEXT,
    PRIMARY KEY(session_id, call_id));
CREATE TABLE findings(
    session_id TEXT NOT NULL, turn INTEGER, seq INTEGER, kind TEXT, level TEXT, text TEXT, detail TEXT, call_id TEXT);
CREATE INDEX findings_session ON findings(session_id);
CREATE TABLE notes(session_id TEXT PRIMARY KEY, text TEXT NOT NULL, updated REAL);
CREATE TABLE bookmarks(
    session_id TEXT NOT NULL, turn INTEGER NOT NULL, line INTEGER, label TEXT, time REAL,
    PRIMARY KEY(session_id, turn, line));
CREATE TABLE layouts(name TEXT PRIMARY KEY, tree TEXT NOT NULL, updated REAL);
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE approvals(time REAL NOT NULL, project TEXT, command TEXT NOT NULL);
CREATE VIRTUAL TABLE fts_prompts USING fts5(text, session_id UNINDEXED, turn UNINDEXED, seq UNINDEXED);
CREATE VIRTUAL TABLE fts_answers USING fts5(text, session_id UNINDEXED, turn UNINDEXED, seq UNINDEXED);
CREATE VIRTUAL TABLE fts_commands USING fts5(text, session_id UNINDEXED, turn UNINDEXED, seq UNINDEXED);
CREATE VIRTUAL TABLE fts_paths USING fts5(text, session_id UNINDEXED, turn UNINDEXED, seq UNINDEXED);
CREATE VIRTUAL TABLE fts_notes USING fts5(text, session_id UNINDEXED, turn UNINDEXED, seq UNINDEXED);
"#];

/// Every table that holds one session's rows rebuilt from the archive, with its session
/// column (notes and bookmarks, and their search rows, are the user's and stay).
pub const SESSION_TABLES: [(&str, &str); 13] = [
    ("sessions", "id"),
    ("turns", "session_id"),
    ("prompts", "session_id"),
    ("answers", "session_id"),
    ("calls", "session_id"),
    ("files", "session_id"),
    ("file_versions", "session_id"),
    ("tests", "session_id"),
    ("findings", "session_id"),
    ("fts_prompts", "session_id"),
    ("fts_answers", "session_id"),
    ("fts_commands", "session_id"),
    ("fts_paths", "session_id"),
];

/// Open (or create) the database and bring its schema up to date.
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    open_waiting(path, Duration::from_secs(5))
}

/// [`open`], waiting at most `busy` for another process's write: the hook must stay
/// within Claude Code's hook timeout (review SYS-17).
pub fn open_waiting(path: &Path, busy: Duration) -> rusqlite::Result<Connection> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(busy)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    migrate(&conn)?;
    Ok(conn)
}

/// An in-memory database with the schema (tests).
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    migrate(&conn)?;
    Ok(conn)
}

/// The schema version stored in the database.
pub fn version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_version(version INTEGER NOT NULL)",
        [],
    )?;
    let v: Option<i64> =
        conn.query_row("SELECT max(version) FROM schema_version", [], |r| r.get(0))?;
    Ok(v.unwrap_or(0))
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    migrate_from(conn, version(conn)?)
}

/// Run the migrations after `current`, the version this process read. Each step takes
/// the write lock first (BEGIN IMMEDIATE) and reads the version again inside it: another
/// process (the app and `ccboard serve` on a fresh database) may have run it since
/// (review STO-12).
fn migrate_from(conn: &Connection, mut current: i64) -> rusqlite::Result<()> {
    while (current as usize) < MIGRATIONS.len() {
        let tx =
            rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
        current = tx
            .query_row("SELECT max(version) FROM schema_version", [], |r| {
                r.get::<_, Option<i64>>(0)
            })?
            .unwrap_or(0);
        if (current as usize) >= MIGRATIONS.len() {
            break;
        }
        tx.execute_batch(MIGRATIONS[current as usize])?;
        current += 1;
        tx.execute("INSERT INTO schema_version(version) VALUES (?1)", [current])?;
        tx.commit()?;
    }
    Ok(())
}

/// Delete every row of one session (notes and bookmarks stay: they are the user's).
pub fn remove_session(conn: &Connection, session_id: &str) -> rusqlite::Result<()> {
    for (table, column) in SESSION_TABLES {
        conn.execute(
            &format!("DELETE FROM {table} WHERE {column} = ?1"),
            [session_id],
        )?;
    }
    Ok(())
}

/// `PRAGMA quick_check` says the file is sound.
pub fn quick_check(conn: &Connection) -> bool {
    let ok: rusqlite::Result<String> = conn.query_row("PRAGMA quick_check", [], |r| r.get(0));
    ok.is_ok_and(|s| s == "ok")
}

/// What each table and column holds, one line each; `docs/SCHEMA.md` is generated from
/// this and the schema (a test fails when the document is stale or a column has none).
pub const COMMENTS: &[(&str, &str)] = &[
    ("schema_version", "One row per migration applied."),
    (
        "schema_version.version",
        "The schema version after the migration.",
    ),
    ("sessions", "One row per archived session."),
    ("sessions.id", "The session id (the log's file name)."),
    ("sessions.project", "The folder Claude Code ran in (`cwd`)."),
    (
        "sessions.title",
        "The session's title (custom title, else the AI title).",
    ),
    (
        "sessions.claude_version",
        "The Claude Code version that wrote the log.",
    ),
    ("sessions.git_branch", "The git branch at the start."),
    ("sessions.started", "UTC time of the first line (ISO 8601)."),
    (
        "sessions.last_update",
        "UTC time of the last line (ISO 8601).",
    ),
    (
        "sessions.size",
        "Bytes of the archived log when it was indexed.",
    ),
    ("sessions.turns", "Number of turns (prompts)."),
    (
        "sessions.cost",
        "Claude Code's last saved total cost in US dollars.",
    ),
    ("sessions.archive", "Path of the archived log."),
    ("turns", "One row per turn."),
    ("turns.session_id", "The session."),
    ("turns.turn", "The turn number, from 1."),
    (
        "turns.prompt",
        "The prompt (first 500 characters; the prompts table has all of it).",
    ),
    ("turns.started", "UTC time of the prompt."),
    (
        "turns.duration_ms",
        "Milliseconds from the prompt to the turn's last call, result or answer.",
    ),
    ("turns.commands", "Bash commands."),
    (
        "turns.failed",
        "Bash commands that failed (denials and interruptions are not failures).",
    ),
    (
        "turns.edits",
        "Edit, Write, MultiEdit and NotebookEdit calls.",
    ),
    ("turns.tools", "Other tool calls."),
    ("turns.errors", "Results that were errors."),
    (
        "turns.tests_ok",
        "1 when the turn's last test run passed, 0 when it failed, empty when none ran.",
    ),
    (
        "turns.tests_failed",
        "Failed tests in the last run, when it failed.",
    ),
    ("turns.output_tokens", "Output tokens."),
    (
        "turns.cost",
        "Estimated cost in US dollars at the session's own rates.",
    ),
    ("prompts", "Every prompt, in full."),
    ("prompts.session_id", "The session."),
    ("prompts.turn", "The turn it started."),
    ("prompts.seq", "Its log line."),
    ("prompts.text", "The prompt as typed."),
    (
        "answers",
        "Every final answer Claude wrote (not progress notes, not API errors).",
    ),
    ("answers.session_id", "The session."),
    ("answers.turn", "The turn."),
    ("answers.seq", "Its log line."),
    ("answers.text", "The answer."),
    ("calls", "Every tool call with how it ended."),
    ("calls.session_id", "The session."),
    ("calls.id", "The call id (`toolu_…`)."),
    ("calls.turn", "The turn."),
    ("calls.seq", "The log line of the call."),
    ("calls.tool", "The tool's name."),
    (
        "calls.summary",
        "One line saying what the call does, e.g. `$ uv run pytest -q`.",
    ),
    ("calls.command", "The full command (Bash only)."),
    (
        "calls.status",
        "running, stale, ok, error, note, denied or interrupted.",
    ),
    ("calls.duration_ms", "Milliseconds from call to result."),
    ("calls.exit_code", "Bash exit code, when known."),
    (
        "calls.output_head",
        "The first 3 lines of the output, each cut at 1,000 characters.",
    ),
    (
        "calls.output_tail",
        "The last 5 lines of the output, each cut at 1,000 characters.",
    ),
    ("files", "Every file a session read or changed."),
    ("files.session_id", "The session."),
    ("files.path", "The file (absolute)."),
    ("files.reads", "Read calls."),
    ("files.edits", "Successful Edit, Write and MultiEdit calls."),
    ("files.by_command", "Bash commands that changed it."),
    ("files.created", "1 when Claude created it."),
    (
        "files.last_turn",
        "The turn of its latest change (or read).",
    ),
    ("file_versions", "Every change Claude made to a file."),
    ("file_versions.session_id", "The session."),
    ("file_versions.path", "The file."),
    ("file_versions.turn", "The turn."),
    ("file_versions.seq", "The log line of the result."),
    ("file_versions.call_id", "The call that made the change."),
    (
        "file_versions.kind",
        "edit, create, overwrite, write or bash.",
    ),
    ("file_versions.added", "Lines added."),
    ("file_versions.removed", "Lines removed."),
    (
        "file_versions.user_modified",
        "1 when Claude Code says the user changed the file after this edit.",
    ),
    ("tests", "Every test run found in a Bash command."),
    ("tests.session_id", "The session."),
    ("tests.call_id", "The Bash call."),
    ("tests.turn", "The turn."),
    ("tests.seq", "The log line of the result."),
    (
        "tests.framework",
        "pytest, unittest, jest, vitest, cargo, go or npm.",
    ),
    ("tests.command", "The command's first line."),
    ("tests.passed", "Tests passed."),
    ("tests.failed", "Tests failed."),
    ("tests.skipped", "Tests skipped or ignored."),
    ("tests.errors", "Errors outside tests."),
    ("tests.ok", "1 when a summary was found and nothing failed."),
    ("tests.failing", "Names of failing tests, one per line."),
    ("findings", "Everything the watchers noticed."),
    ("findings.session_id", "The session."),
    ("findings.turn", "The turn."),
    ("findings.seq", "The log line it is about."),
    ("findings.kind", "danger, secret or claim."),
    ("findings.level", "danger, caution or info."),
    (
        "findings.text",
        "What was noticed (never a secret's value).",
    ),
    ("findings.detail", "More detail."),
    (
        "findings.call_id",
        "The call (or the prompt's or answer's uuid) it is about.",
    ),
    ("notes", "The user's notes, one text per session."),
    ("notes.session_id", "The session."),
    ("notes.text", "The notes."),
    ("notes.updated", "Seconds since 1970 of the last change."),
    ("bookmarks", "Turns (and lines) the user bookmarked."),
    ("bookmarks.session_id", "The session."),
    ("bookmarks.turn", "The turn."),
    (
        "bookmarks.line",
        "A log line in the turn, when one was marked.",
    ),
    ("bookmarks.label", "What it was about."),
    ("bookmarks.time", "Seconds since 1970 when it was made."),
    (
        "layouts",
        "Saved board layouts by name (`last` is saved on every change).",
    ),
    ("layouts.name", "The layout's name."),
    ("layouts.tree", "The layout tree as JSON (PLAN 9.3)."),
    ("layouts.updated", "Seconds since 1970 of the last save."),
    (
        "settings",
        "Settings the user changed (defaults are not stored).",
    ),
    ("settings.key", "The setting."),
    ("settings.value", "Its value as JSON."),
    (
        "approvals",
        "Commands the user approved by hand at a permission prompt.",
    ),
    ("approvals.time", "Seconds since 1970."),
    ("approvals.project", "The session's folder."),
    ("approvals.command", "The command."),
    ("fts_prompts", "Full-text search over prompts (FTS5)."),
    ("fts_answers", "Full-text search over answers (FTS5)."),
    (
        "fts_commands",
        "Full-text search over Bash commands (FTS5).",
    ),
    (
        "fts_paths",
        "Full-text search over changed file paths (FTS5), one row per change.",
    ),
    ("fts_notes", "Full-text search over notes (FTS5)."),
    ("fts.text", "The searchable text."),
    ("fts.session_id", "The session."),
    ("fts.turn", "The turn."),
    ("fts.seq", "The log line."),
];

/// The comment for a table (`table`) or a column (`table.column`).
pub fn comment(key: &str) -> Option<&'static str> {
    let shared = key
        .strip_prefix("fts_")
        .and_then(|rest| rest.split_once('.'))
        .map(|(_, col)| format!("fts.{col}"));
    let key = shared.as_deref().unwrap_or(key);
    COMMENTS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// `docs/SCHEMA.md`, generated from the schema and [`COMMENTS`].
pub fn schema_markdown(conn: &Connection) -> rusqlite::Result<String> {
    let mut out = vec![
        "# Database schema".to_string(),
        String::new(),
        "Generated from the code (`crates/core/src/store/db.rs`); a test fails when it is stale."
            .to_string(),
        format!("Schema version {SCHEMA_VERSION}. The file is `<app dir>/ccboard.sqlite`."),
        format!(
            "`ccboard reindex` rebuilds these tables from the archive: {}. The others",
            SESSION_TABLES.map(|(t, _)| format!("`{t}`")).join(", ")
        ),
        "(notes, bookmarks, layouts, settings, approvals, `fts_notes`, built from the notes, and"
            .to_string(),
        "`schema_version`) are the user's and stay.".to_string(),
        "Migrations run forward only, each in one transaction that adds one `schema_version` row;"
            .to_string(),
        "nothing is ever migrated back.".to_string(),
        "Query it with `ccboard query \"<sql>\"` (read-only).".to_string(),
    ];
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
         AND name NOT GLOB 'fts_*_*' ORDER BY rowid",
    )?;
    let tables: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for table in tables {
        out.extend([String::new(), format!("## {table}"), String::new()]);
        out.push(comment(&table).unwrap_or("").to_string());
        out.extend([
            String::new(),
            "| column | type | meaning |".to_string(),
            "|---|---|---|".to_string(),
        ]);
        let mut cols = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let rows = cols.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        for row in rows {
            let (name, kind) = row?;
            let meaning = comment(&format!("{table}.{name}")).unwrap_or("");
            let kind = if kind.is_empty() {
                "any"
            } else {
                kind.as_str()
            };
            out.push(format!("| `{name}` | {kind} | {meaning} |"));
        }
    }
    // the indexes (review STO-D2): their names and what they cover
    let mut idx = conn.prepare(
        "SELECT name, tbl_name, sql FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL
         ORDER BY name",
    )?;
    let indexes: Vec<(String, String, String)> = idx
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    if !indexes.is_empty() {
        out.extend([
            String::new(),
            "## Indexes".to_string(),
            String::new(),
            "| index | table | columns |".to_string(),
            "|---|---|---|".to_string(),
        ]);
        for (name, table, sql) in indexes {
            let columns = sql
                .rsplit_once('(')
                .map_or("", |(_, rest)| rest.trim_end_matches(')'));
            out.push(format!("| `{name}` | `{table}` | {columns} |"));
        }
    }
    Ok(out.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_another_process_ran_after_this_one_read_the_version_is_skipped() {
        // review STO-12: the app and `ccboard serve` starting on a fresh database both
        // read version 0; the second ran migration 0 again ("table sessions already
        // exists") and its hub went on with no database. Here the first process is a
        // whole migration between this one's read of the version and its first step.
        let path = std::env::temp_dir().join(format!(
            "ccboard-migrate-race-{}-{}.sqlite",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_file(&path);
        let late = Connection::open(&path).unwrap();
        let stale = version(&late).unwrap();
        assert_eq!(stale, 0);
        let first = Connection::open(&path).unwrap();
        migrate(&first).unwrap();
        let result = migrate_from(&late, stale);
        let _ = std::fs::remove_file(&path);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(version(&late).unwrap(), MIGRATIONS.len() as i64);
    }
}
