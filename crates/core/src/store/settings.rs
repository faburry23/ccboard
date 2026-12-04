//! Settings (only the values the user changed are stored; PLAN section 12) and the
//! commands the user approved by hand, with the allow rules that would stop the
//! prompts (port of the reference's `approvals.py`).

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::Value;

use crate::watch::shell::tokenize;

/// Every stored setting.
pub fn get_all(conn: &Connection) -> rusqlite::Result<BTreeMap<String, Value>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (key, text) = row?;
        out.insert(
            key,
            serde_json::from_str(&text).unwrap_or(Value::String(text)),
        );
    }
    Ok(out)
}

/// The saved `recording` setting (PLAN 12): on when it is unset or the database cannot
/// be read. The desktop app and `ccboard serve` start with it (3.6).
pub fn recording(app_dir: &std::path::Path) -> bool {
    crate::store::db::open(&crate::store::db_path(app_dir))
        .ok()
        .and_then(|c| get_all(&c).ok())
        .and_then(|s| s.get("recording").and_then(Value::as_bool))
        .unwrap_or(true)
}

/// What a settings change says about recording: on or off, back to on when the setting
/// is removed (`null`), nothing when it is not in the change.
pub fn recording_change(values: &BTreeMap<String, Value>) -> Option<bool> {
    match values.get("recording")? {
        Value::Bool(on) => Some(*on),
        Value::Null => Some(true),
        _ => None,
    }
}

/// What a settings change says about launch at login: on or off, back to off (its
/// default) when the setting is removed, nothing when it is not in the change.
pub fn launch_at_login_change(values: &BTreeMap<String, Value>) -> Option<bool> {
    match values.get("launch_at_login")? {
        Value::Bool(on) => Some(*on),
        Value::Null => Some(false),
        _ => None,
    }
}

/// Store settings; a `null` value removes the setting (back to its default).
pub fn put(conn: &Connection, values: &BTreeMap<String, Value>) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (key, value) in values {
        if value.is_null() {
            tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        } else {
            tx.execute(
                "INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)",
                params![key, value.to_string()],
            )?;
        }
    }
    tx.commit()
}

/// Remove the board's "seen" lists of a session (`ack:<pane>:<session>`, the entries
/// cleared in the errors and tasks panes): the session is gone, and every `settings` frame
/// carries them (review BRD-21). Returns how many were removed.
pub fn drop_acks(conn: &Connection, session_id: &str) -> rusqlite::Result<usize> {
    let suffix = format!(":{session_id}");
    let keys: Vec<String> = conn
        .prepare("SELECT key FROM settings WHERE key LIKE 'ack:%'")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut removed = 0;
    for key in keys {
        // `ack:` + a pane's id (no colon) + `:<session>`
        let pane = key
            .strip_prefix("ack:")
            .and_then(|rest| rest.strip_suffix(suffix.as_str()));
        if pane.is_some_and(|p| !p.contains(':')) {
            removed += conn.execute("DELETE FROM settings WHERE key = ?1", [&key])?;
        }
    }
    Ok(removed)
}

/// First words whose second word is the real command (git push, npm test, uv run ...).
const SUBCOMMANDS: [&str; 21] = [
    "git",
    "npm",
    "pnpm",
    "yarn",
    "bun",
    "uv",
    "make",
    "cargo",
    "go",
    "docker",
    "kubectl",
    "pip",
    "brew",
    "poetry",
    "gh",
    "terraform",
    "python",
    "python3",
    "node",
    "npx",
    "uvx",
];
/// `<x> run <tool>`: three words.
const RUNNERS: [&str; 6] = ["npm", "pnpm", "yarn", "bun", "uv", "poetry"];

/// Note that the user approved a command by hand.
pub fn record_approval(
    conn: &Connection,
    project: Option<&str>,
    command: &str,
    time: f64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO approvals(time, project, command) VALUES (?1, ?2, ?3)",
        params![time, project, command],
    )?;
    Ok(())
}

/// The words a rule should match: `uv run pytest -q tests` → `uv run pytest`.
pub fn prefix(command: &str) -> String {
    let first = command.trim().split("&&").next().unwrap_or("");
    let first = first
        .split(';')
        .next()
        .unwrap_or("")
        .split('|')
        .next()
        .unwrap_or("");
    let mut words =
        tokenize(first).unwrap_or_else(|| first.split_whitespace().map(str::to_string).collect());
    while words
        .first()
        .is_some_and(|w| w.contains('=') && !w.starts_with('-'))
    {
        words.remove(0); // VAR=value prefixes
    }
    let Some(head) = words.first() else {
        return String::new();
    };
    if RUNNERS.contains(&head.as_str()) && words.len() >= 3 && words[1] == "run" {
        return words[..3].join(" ");
    }
    if SUBCOMMANDS.contains(&head.as_str()) && words.len() >= 2 {
        if head.starts_with("python") && words[1] == "-m" && words.len() >= 3 {
            return words[..3].join(" ");
        }
        return words[..2].join(" ");
    }
    head.clone()
}

/// An allow rule for a prefix.
pub fn rule(prefix: &str) -> String {
    format!("Bash({prefix}:*)")
}

/// One suggested allow rule.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    /// The command prefix.
    pub prefix: String,
    /// Times it was approved by hand.
    pub count: u64,
    /// The rule to paste into `permissions.allow`.
    pub rule: String,
    /// One command it was approved for.
    pub example: String,
    /// The last time it was approved, in seconds since 1970.
    pub last: f64,
}

/// Allow rules for the commands approved by hand in the last `days`, most often first.
pub fn suggest(
    conn: &Connection,
    days: Option<f64>,
    now: f64,
) -> rusqlite::Result<Vec<Suggestion>> {
    let since = days.map_or(f64::MIN, |d| now - d * 86_400.0);
    let mut stmt =
        conn.prepare("SELECT command, time FROM approvals WHERE time >= ?1 ORDER BY time")?;
    let commands: Vec<(String, f64)> = stmt
        .query_map([since], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut order: Vec<String> = Vec::new();
    let mut counts: BTreeMap<String, (u64, String, f64)> = BTreeMap::new();
    for (command, time) in commands {
        let p = prefix(&command);
        if p.is_empty() {
            continue;
        }
        let entry = counts.entry(p.clone()).or_insert_with(|| {
            order.push(p.clone());
            (0, command.clone(), time)
        });
        entry.0 += 1;
        entry.2 = entry.2.max(time);
    }
    let mut out: Vec<Suggestion> = order
        .into_iter()
        .map(|p| {
            let (count, example, last) = counts[&p].clone();
            Suggestion {
                rule: rule(&p),
                prefix: p,
                count,
                example,
                last,
            }
        })
        .collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.count)); // stable: ties keep first-seen order
    Ok(out)
}
