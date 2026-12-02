//! Is Claude working, done, or waiting for the user? Read from Claude Code's live
//! session file (`<claude dir>/sessions/<pid>.json`, undocumented):
//!
//! - `status`: `busy` | `idle` | `waiting`
//! - `waitingFor`: `permission prompt` | `input needed` | `dialog open` (when waiting)
//! - `statusUpdatedAt`: ms since 1970 of the last change
//!
//! When no such file exists for the session, the state is inferred from the log.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What Claude Code is doing right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveState {
    /// Claude is working.
    Working,
    /// Claude finished; the user's turn.
    YourTurn,
    /// A permission prompt is open.
    NeedsApproval,
    /// A question or dialog is open.
    NeedsInput,
    /// No Claude Code process for this session.
    #[default]
    NotRunning,
}

/// The live status of one session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LiveStatus {
    /// What Claude is doing.
    pub state: LiveState,
    /// Claude Code's `waitingFor` text, when waiting.
    pub detail: Option<String>,
    /// Milliseconds since 1970 of the last change, when known.
    pub since: Option<i64>,
    /// The Claude Code process, when known.
    pub pid: Option<u32>,
    /// True when the state was inferred from the log, not read from Claude Code.
    pub inferred: bool,
}

/// Facts from the log, for when Claude Code's live file is missing.
#[derive(Debug, Clone, Copy, Default)]
pub struct LogFacts {
    /// An AskUserQuestion call has no answer yet.
    pub open_question: bool,
    /// Some tool call has no result yet.
    pub open_call: bool,
    /// The newest event is an answer (a final AssistantText).
    pub answered: bool,
}

/// Reads the live status of one session, remembering which file holds it.
#[derive(Debug)]
pub struct StatusReader {
    sessions_dir: PathBuf,
    session_id: String,
    file: Option<PathBuf>,
}

impl StatusReader {
    /// A reader for `session_id` under `<claude dir>/sessions`.
    pub fn new(claude_dir: &Path, session_id: &str) -> Self {
        Self {
            sessions_dir: claude_dir.join("sessions"),
            session_id: session_id.to_string(),
            file: None,
        }
    }

    /// The status now: from Claude Code's file when there is one with a live process,
    /// else inferred from the log.
    pub fn read(&mut self, facts: LogFacts) -> LiveStatus {
        let cached = self
            .file
            .as_deref()
            .and_then(|f| read_live(f, &self.session_id));
        // a cached file whose process died is looked past: a resumed session has a new
        // file (review FOL-3)
        let found = match cached {
            Some(Live::Running(d)) => Some(Live::Running(d)),
            _ => self.scan(),
        };
        match found {
            Some(Live::Running(d)) => interpret(&d),
            Some(Live::Dead) => LiveStatus::default(),
            None => infer(facts),
        }
    }

    fn scan(&mut self) -> Option<Live> {
        self.file = None;
        let mut newest: Option<(Value, PathBuf)> = None;
        let mut dead = false;
        for path in json_files(&self.sessions_dir) {
            match read_live(&path, &self.session_id) {
                Some(Live::Running(d)) => {
                    let newer = newest
                        .as_ref()
                        .is_none_or(|(n, _)| updated(&d) > updated(n));
                    if newer {
                        newest = Some((d, path));
                    }
                }
                Some(Live::Dead) => dead = true,
                None => {}
            }
        }
        match newest {
            Some((d, path)) => {
                self.file = Some(path);
                Some(Live::Running(d))
            }
            None if dead => Some(Live::Dead),
            None => None,
        }
    }
}

enum Live {
    Running(Value),
    Dead,
}

/// The file's content when it is about this session: running when its pid is alive.
fn read_live(path: &Path, session_id: &str) -> Option<Live> {
    let d: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if d.get("sessionId").and_then(Value::as_str) != Some(session_id) {
        return None;
    }
    let pid = d
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|p| u32::try_from(p).ok());
    match pid {
        Some(pid) if pid_alive(pid) => Some(Live::Running(d)),
        _ => Some(Live::Dead),
    }
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let paths = entries.flatten().map(|e| e.path());
    paths
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect()
}

/// When the file last changed: `statusUpdatedAt`, else `updatedAt`, as `interpret` reads
/// them (review FOL-15).
fn updated(d: &Value) -> i64 {
    ["statusUpdatedAt", "updatedAt"]
        .iter()
        .find_map(|k| d.get(*k).and_then(Value::as_i64))
        .unwrap_or(0)
}

fn interpret(d: &Value) -> LiveStatus {
    let since = ["statusUpdatedAt", "updatedAt"]
        .iter()
        .find_map(|k| d.get(*k).and_then(Value::as_f64))
        .map(|ms| ms as i64);
    let waiting = d
        .get("waitingFor")
        .and_then(Value::as_str)
        .map(str::to_string);
    let pid = d.get("pid").and_then(Value::as_u64).map(|p| p as u32);
    let (state, detail) = match d.get("status").and_then(Value::as_str) {
        Some("busy") => (LiveState::Working, None),
        Some("waiting") if waiting.as_deref() == Some("permission prompt") => {
            (LiveState::NeedsApproval, waiting)
        }
        Some("waiting") => (LiveState::NeedsInput, waiting),
        _ => (LiveState::YourTurn, None),
    };
    LiveStatus {
        state,
        detail,
        since,
        pid,
        inferred: false,
    }
}

/// PLAN 7.2's rules for a session whose live file is missing.
pub fn infer(facts: LogFacts) -> LiveStatus {
    let state = if facts.open_question {
        LiveState::NeedsInput
    } else if facts.open_call {
        LiveState::Working
    } else if facts.answered {
        LiveState::YourTurn
    } else {
        LiveState::NotRunning
    };
    LiveStatus {
        state,
        inferred: true,
        ..LiveStatus::default()
    }
}

/// True when a process with this id exists.
pub fn pid_alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    let what = ProcessesToUpdate::Some(&[pid]);
    system.refresh_processes_specifics(what, true, ProcessRefreshKind::nothing());
    system.process(pid).is_some()
}

/// One Claude Code process alive now, as the strip lists it (3.2): never what it runs or
/// asks, only its state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveSession {
    /// The session id.
    pub id: String,
    /// The folder it was started in.
    pub cwd: String,
    /// What Claude is doing there.
    pub state: LiveState,
    /// When that state began, in ms since 1970, when known.
    pub since: Option<i64>,
    /// When the process started, in ms since 1970, when known.
    pub started: Option<i64>,
}

/// Every Claude Code process alive now (`<claude dir>/sessions/<pid>.json` with a live
/// pid), newest start first, one per session id (the newest file's).
pub fn live_sessions(claude_dir: &Path) -> Vec<LiveSession> {
    let mut out: Vec<(i64, LiveSession)> = Vec::new();
    for path in json_files(&claude_dir.join("sessions")) {
        let Some(d) = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            continue;
        };
        let Some(id) = d
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let alive = d
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|p| u32::try_from(p).ok())
            .is_some_and(pid_alive);
        if !alive {
            continue;
        }
        let live = interpret(&d);
        let started = d
            .get("startedAt")
            .and_then(Value::as_f64)
            .map(|ms| ms as i64);
        let session = LiveSession {
            id: id.to_string(),
            cwd: d
                .get("cwd")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            state: live.state,
            since: live.since,
            started,
        };
        match out.iter_mut().find(|(_, s)| s.id == session.id) {
            Some(seen) if updated(&d) > seen.0 => *seen = (updated(&d), session),
            Some(_) => {}
            None => out.push((updated(&d), session)),
        }
    }
    let mut list: Vec<LiveSession> = out.into_iter().map(|(_, s)| s).collect();
    list.sort_by(|a, b| b.started.cmp(&a.started).then_with(|| a.id.cmp(&b.id)));
    list
}
