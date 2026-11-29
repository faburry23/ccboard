//! Notes and bookmarks: the user's own words about a session. They are not rebuilt
//! from the archive, and retention and reindex leave them alone.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::paths::now_secs;

/// A session's notes ("" when none).
pub fn notes_get(conn: &Connection, session_id: &str) -> rusqlite::Result<String> {
    let text = conn
        .query_row(
            "SELECT text FROM notes WHERE session_id = ?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(text.unwrap_or_default())
}

/// Replace a session's notes (and their search rows).
pub fn notes_set(conn: &Connection, session_id: &str, text: &str) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO notes(session_id, text, updated) VALUES (?1, ?2, ?3)",
        params![session_id, text, now_secs()],
    )?;
    tx.execute("DELETE FROM fts_notes WHERE session_id = ?1", [session_id])?;
    if !text.trim().is_empty() {
        tx.execute(
            "INSERT INTO fts_notes(text, session_id, turn, seq) VALUES (?1, ?2, 0, 0)",
            params![text, session_id],
        )?;
    }
    tx.commit()
}

/// A bookmarked turn (and line).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    /// The turn.
    pub turn: i64,
    /// A log line in the turn, when one was marked.
    pub line: Option<i64>,
    /// What it was about.
    pub label: String,
    /// When it was made, in seconds since 1970.
    pub time: f64,
}

/// A session's bookmarks, by turn.
pub fn marks(conn: &Connection, session_id: &str) -> rusqlite::Result<Vec<Mark>> {
    let mut stmt = conn.prepare("SELECT turn, line, label, time FROM bookmarks WHERE session_id = ?1 ORDER BY turn, coalesce(line, 0)")?;
    let rows = stmt.query_map([session_id], |r| {
        Ok(Mark {
            turn: r.get(0)?,
            line: r.get(1)?,
            label: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
            time: r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
        })
    })?;
    rows.collect()
}

/// Mark (turn, line), or unmark it if it is marked. True when it is now marked.
pub fn toggle_mark(
    conn: &Connection,
    session_id: &str,
    turn: i64,
    line: Option<i64>,
    label: &str,
) -> rusqlite::Result<bool> {
    let removed = conn.execute(
        "DELETE FROM bookmarks WHERE session_id = ?1 AND turn = ?2 AND line IS ?3",
        params![session_id, turn, line],
    )?;
    if removed > 0 {
        return Ok(false);
    }
    let label: String = label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(100)
        .collect();
    conn.execute(
        "INSERT INTO bookmarks(session_id, turn, line, label, time) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![session_id, turn, line, label, now_secs()],
    )?;
    Ok(true)
}

/// Replace a session's bookmarked turns (the `marks_set` frame).
pub fn set_marks(conn: &Connection, session_id: &str, turns: &[i64]) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM bookmarks WHERE session_id = ?1 AND line IS NULL",
        [session_id],
    )?;
    for turn in turns {
        tx.execute(
            "INSERT OR IGNORE INTO bookmarks(session_id, turn, line, label, time) VALUES (?1, ?2, NULL, '', ?3)",
            params![session_id, turn, now_secs()],
        )?;
    }
    tx.commit()
}

/// Replace a session's bookmarks: (turn, line, label) each.
pub fn replace_marks(
    conn: &Connection,
    session_id: &str,
    marks: &[(i64, Option<i64>, String)],
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM bookmarks WHERE session_id = ?1", [session_id])?;
    for (turn, line, label) in marks {
        tx.execute(
            "INSERT OR IGNORE INTO bookmarks(session_id, turn, line, label, time) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session_id, turn, line, label, now_secs()],
        )?;
    }
    tx.commit()
}

/// The first bookmark after `after_turn`, wrapping around to the first.
pub fn next_mark(marks: &[Mark], after_turn: Option<i64>) -> Option<&Mark> {
    let first = marks.first()?;
    let Some(after) = after_turn else {
        return Some(first);
    };
    Some(marks.iter().find(|m| m.turn > after).unwrap_or(first))
}
