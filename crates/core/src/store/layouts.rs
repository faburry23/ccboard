//! Saved layouts, by name (the tree format of PLAN 9.3, stored as JSON text). `last`
//! is the layout the board saves on every change.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use crate::paths::now_secs;

/// The names of the saved layouts.
pub fn list(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM layouts ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

/// One layout's tree.
pub fn get(conn: &Connection, name: &str) -> rusqlite::Result<Option<Value>> {
    let text: Option<String> = conn
        .query_row("SELECT tree FROM layouts WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
}

/// Save a layout.
pub fn put(conn: &Connection, name: &str, tree: &Value) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO layouts(name, tree, updated) VALUES (?1, ?2, ?3)",
        params![name, tree.to_string(), now_secs()],
    )?;
    Ok(())
}

/// Delete a layout; true when there was one.
pub fn delete(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM layouts WHERE name = ?1", [name])? > 0)
}
