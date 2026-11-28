//! `ccboard hook`: what Claude Code runs on SessionStart, Notification and Stop (PLAN
//! 7.8). It reads JSON on stdin and always exits 0. On SessionStart it writes a pointer
//! file (which log the new session uses); on Notification and Stop it touches the wake
//! file. It prints nothing, except, with the opt-in `--carry-over`, the previous
//! session's open to-dos on a fresh start or `/clear`: Claude Code adds that text to
//! Claude's context, and it is the only thing ccboard ever hands to Claude.

use std::io::Read;
use std::path::{Path, PathBuf};

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
use ccboard_core::follow::locator::encode_project;
use ccboard_core::model::{EventBody, TodoUpdate};
use ccboard_core::paths::{Dirs, mtime, now_secs};
use ccboard_core::store::archive::write_atomic;
use ccboard_core::store::{archive_dir, db, db_path, notes};
use serde_json::{Value, json};

/// The events that only wake the board.
pub const WAKE_EVENTS: [&str; 2] = ["Notification", "Stop"];

#[derive(clap::Args)]
pub struct Args {
    /// On a fresh start or /clear, give Claude the previous session's open to-dos.
    #[arg(long)]
    carry_over: bool,
}

pub fn run(args: &Args) -> u8 {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let Ok(payload) = serde_json::from_slice::<Value>(&input) else {
        return 0;
    };
    if !payload.is_object() {
        return 0;
    }
    let dirs = Dirs::from_env();
    let event = payload
        .get("hook_event_name")
        .and_then(Value::as_str)
        .unwrap_or("");
    if WAKE_EVENTS.contains(&event) {
        let _ = std::fs::create_dir_all(&dirs.app);
        let _ = write_atomic(
            &dirs.app.join("wake"),
            format!("{}\n", now_secs()).as_bytes(),
        );
        return 0;
    }
    if record(&dirs, &payload) {
        let text = carry_over(&dirs, &payload);
        if args.carry_over && !text.is_empty() {
            println!("{text}");
        }
    }
    0
}

/// Write the pointer file for a starting session; false for a subagent or bad input.
pub fn record(dirs: &Dirs, payload: &Value) -> bool {
    let s = |k: &str| {
        payload
            .get(k)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
    };
    let (Some(transcript), Some(cwd)) = (s("transcript_path"), s("cwd")) else {
        return false;
    };
    if s("agent_id").is_some() {
        return false; // a subagent's own start: keep following the main session
    }
    let id = s("session_id")
        .map(str::to_string)
        .unwrap_or_else(|| stem(Path::new(transcript)));
    let pointer = json!({"transcript_path": transcript, "session_id": id, "cwd": cwd, "source": s("source"), "time": now_secs()});
    let dir = dirs.app.join("sessions");
    std::fs::create_dir_all(&dir).is_ok()
        && write_atomic(
            &dir.join(format!("{id}.json")),
            pointer.to_string().as_bytes(),
        )
        .is_ok()
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// The newest other session log of this project (the archived copy when it is longer).
fn previous_session(dirs: &Dirs, cwd: &str, exclude: &str) -> Option<PathBuf> {
    let folder = dirs
        .claude
        .join("projects")
        .join(encode_project(Path::new(cwd)));
    let logs = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path());
    let logs = logs.filter(|p| p.extension().is_some_and(|x| x == "jsonl") && stem(p) != exclude);
    let newest = logs.max_by(|a, b| mtime(a).total_cmp(&mtime(b)))?;
    let archived = archive_dir(&dirs.app).join(newest.file_name()?);
    let len = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    Some(if archived.exists() && len(&archived) >= len(&newest) {
        archived
    } else {
        newest
    })
}

/// On a fresh start or /clear: copy the previous session's notes to the new session and
/// return its open to-dos as text (printed only with `--carry-over`).
pub fn carry_over(dirs: &Dirs, payload: &Value) -> String {
    let s = |k: &str| payload.get(k).and_then(Value::as_str);
    if !matches!(s("source"), Some("clear" | "startup")) || s("agent_id").is_some() {
        return String::new();
    }
    let (Some(cwd), Some(new_id)) = (s("cwd"), s("session_id")) else {
        return String::new();
    };
    let Some(prev) = previous_session(dirs, cwd, new_id) else {
        return String::new();
    };
    let Ok(bytes) = std::fs::read(&prev) else {
        return String::new();
    };
    let mut adapter = ClaudeAdapter::new();
    let mut last: Option<TodoUpdate> = None;
    for line in bytes.split_inclusive(|b| *b == b'\n') {
        for e in adapter.feed(line) {
            if let EventBody::TodoUpdate(u) = e.body {
                last = Some(u);
            }
        }
    }
    let prev_id = stem(&prev);
    copy_notes(dirs, &prev_id, new_id);
    let open: Vec<_> = last
        .map(|u| u.items)
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.status != "completed")
        .collect();
    if open.is_empty() {
        return String::new();
    }
    let when: String = adapter
        .meta()
        .last
        .clone()
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect();
    let short: String = prev_id.chars().take(8).collect();
    let mut out = vec![format!(
        "Open to-dos carried over by ccboard from the previous session in this folder ({short}, {when}). Recreate them with TaskCreate (same subjects and priorities, in_progress ones as pending) before other work, and keep TODO.md in sync:"
    )];
    for i in open {
        let priority = i
            .priority
            .map(|p| format!(" (priority {p})"))
            .unwrap_or_default();
        out.push(format!("- [{}] {}{priority}", i.status, i.subject));
    }
    out.join("\n")
}

fn copy_notes(dirs: &Dirs, from: &str, to: &str) {
    let path = db_path(&dirs.app);
    if !path.exists() {
        return;
    }
    let Ok(conn) = db::open(&path) else { return };
    let text = notes::notes_get(&conn, from).unwrap_or_default();
    if text.trim().is_empty() || !notes::notes_get(&conn, to).unwrap_or_default().is_empty() {
        return;
    }
    let short: String = from.chars().take(8).collect();
    let _ = notes::notes_set(
        &conn,
        to,
        &format!(
            "<!-- carried over from session {short} -->\n\n{}\n",
            text.trim()
        ),
    );
}

/// The `settings.json` fragment that registers the hook.
pub fn settings_snippet(command: &str, carry_over: bool) -> Value {
    let entry = |cmd: &str| json!([{"hooks": [{"type": "command", "command": cmd, "timeout": 5}]}]);
    let start = if carry_over {
        format!("{command} --carry-over")
    } else {
        command.to_string()
    };
    json!({"hooks": {"SessionStart": entry(&start), "Notification": entry(command), "Stop": entry(command)}})
}
