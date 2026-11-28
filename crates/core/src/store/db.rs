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
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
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
    let mut current = version(conn)?;
    while (current as usize) < MIGRATIONS.len() {
        let tx = conn.unchecked_transaction()?;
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
