//! `ccboard status`: Claude's state in one line, for a status bar or a script. No full
//! parse: Claude Code's live status file plus the last 64 KB of the log.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
use ccboard_core::follow::status::{LogFacts, StatusReader};
use ccboard_core::follow::{LiveState, LiveStatus, Locator, Target};
use ccboard_core::model::EventBody;
use ccboard_core::paths::{Dirs, now_secs};
use serde_json::json;

use crate::Which;

/// Bytes read from the end of the log.
const TAIL_BYTES: u64 = 64 * 1024;

#[derive(clap::Args)]
pub struct Args {
    /// No elapsed time.
    #[arg(long)]
    short: bool,
    /// One JSON object.
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    which: Which,
}

/// The locator target for the usual `--project`, `--any`, `--session` options.
pub fn target(which: &Which) -> anyhow::Result<Target> {
    Ok(match (&which.session, which.any, &which.project) {
        (Some(s), _, _) => Target::Explicit(s.clone()),
        (None, true, _) => Target::Any,
        (None, false, Some(p)) => Target::Project(p.clone()),
        (None, false, None) => Target::Project(std::env::current_dir()?),
    })
}

/// What the end of the log says: the newest call without a result, and the facts the
/// status inference needs.
pub fn tail(path: &Path) -> (String, LogFacts) {
    let Ok(mut file) = std::fs::File::open(path) else {
        return (String::new(), LogFacts::default());
    };
    let size = file.seek(SeekFrom::End(0)).unwrap_or(0);
    let mut data = Vec::new();
    let _ = file
        .seek(SeekFrom::Start(size.saturating_sub(TAIL_BYTES)))
        .and_then(|_| file.read_to_end(&mut data));
    let mut lines: Vec<&[u8]> = data.split(|b| *b == b'\n').collect();
    if size > TAIL_BYTES && !lines.is_empty() {
        lines.remove(0); // the first one is cut
    }
    let mut adapter = ClaudeAdapter::new();
    let mut answered = false;
    for line in lines {
        for e in adapter.feed(line) {
            match &e.body {
                EventBody::AssistantText(t) => answered = t.r#final && !t.is_error,
                EventBody::UserPrompt(_) | EventBody::ToolCall(_) | EventBody::ToolResult(_) => {
                    answered = false
                }
                _ => {}
            }
        }
    }
    let pending = adapter.pending_calls();
    let doing = pending
        .last()
        .map(|c| c.summary.clone())
        .unwrap_or_default();
    let facts = LogFacts {
        open_question: pending.iter().any(|c| c.name == "AskUserQuestion"),
        open_call: !pending.is_empty(),
        answered,
    };
    (doing, facts)
}

/// "45s", "3m05s", "2h07m" since a time in ms since 1970.
pub fn elapsed(since_ms: Option<i64>) -> String {
    let Some(since) = since_ms else {
        return String::new();
    };
    let s = ((now_secs() * 1000.0) as i64 - since).max(0) / 1000;
    match s {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m{:02}s", s / 60, s % 60),
        s => format!("{}h{:02}m", s / 3600, s % 3600 / 60),
    }
}

/// The one line.
pub fn line(live: &LiveStatus, doing: &str, short: bool) -> String {
    let ago = if short {
        String::new()
    } else {
        elapsed(live.since)
    };
    let ago = if ago.is_empty() {
        ago
    } else {
        format!(" {ago}")
    };
    let detail = live.detail.as_deref().unwrap_or("");
    match live.state {
        LiveState::Working => {
            format!("◐ WORKING{ago}")
                + &if doing.is_empty() {
                    String::new()
                } else {
                    format!(" · {doing}")
                }
        }
        LiveState::YourTurn => format!("✓ YOUR TURN{ago}"),
        LiveState::NeedsApproval => {
            let what = [detail, doing]
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or("permission prompt");
            format!("⚠ NEEDS APPROVAL · {what}")
        }
        LiveState::NeedsInput if detail == "dialog open" => "▣ DIALOG OPEN".into(),
        LiveState::NeedsInput => format!("⚠ NEEDS INPUT · {detail}")
            .trim_end_matches([' ', '·'])
            .to_string(),
        LiveState::NotRunning => "○ NOT RUNNING".into(),
    }
}

/// `status`'s exit code when it could not say (an error), apart from every state's.
pub const ERROR: u8 = 6;

/// The exit code for a state.
pub fn code(state: LiveState) -> u8 {
    match state {
        LiveState::Working => 0,
        LiveState::YourTurn => 1,
        LiveState::NeedsApproval => 2,
        LiveState::NeedsInput => 3,
        LiveState::NotRunning => 4,
    }
}

pub fn run(args: &Args) -> anyhow::Result<u8> {
    let dirs = Dirs::from_env();
    let Some(session) = Locator::new(dirs.clone(), target(&args.which)?).poll() else {
        if args.json {
            println!("{}", json!({"state": "no_session", "code": 5}));
        } else {
            println!("– no session");
        }
        return Ok(5);
    };
    let (doing, facts) = tail(&session.path);
    let live = StatusReader::new(&dirs.claude, &session.session_id).read(facts);
    let shown = if matches!(live.state, LiveState::Working | LiveState::NeedsApproval) {
        doing
    } else {
        String::new()
    };
    let code = code(live.state);
    if args.json {
        let state = serde_json::to_value(live.state)?;
        println!(
            "{}",
            json!({"state": state, "detail": live.detail, "since": live.since, "doing": shown, "inferred": live.inferred,
                   "session": session.session_id, "path": session.path, "code": code})
        );
    } else {
        println!("{}", line(&live, &shown, args.short));
    }
    Ok(code)
}
