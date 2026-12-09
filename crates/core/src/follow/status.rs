//! Is Claude working, done, or waiting for the user? Read from Claude Code's live
//! session file (`<claude dir>/sessions/<pid>.json`, undocumented):
//!
//! - `status`: `busy` | `idle` | `waiting`
//! - `waitingFor`: `permission prompt` | `input needed` | `dialog open` (when waiting)
//! - `statusUpdatedAt`: ms since 1970 of the last change
//!
//! When no such file exists for the session, the state is inferred from the log. A
//! session the hook saw end (`<app dir>/sessions/<id>.ended`, on SessionEnd) is not
//! running, whatever its log says.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths::{Dirs, mtime};

/// When the hook saw session `id` end (its `.ended` mark's mtime), if it did.
pub fn ended_at(app_dir: &Path, id: &str) -> Option<f64> {
    let mark = app_dir.join("sessions").join(format!("{id}.ended"));
    mark.exists().then(|| mtime(&mark))
}

/// The processes written in session `id`'s ended mark: the hook's ancestors, among them
/// the Claude Code process that ended (owner's note 29). None for a mark that names none
/// (written before, the time only).
pub fn ended_pids(app_dir: &Path, id: &str) -> Option<Vec<u32>> {
    let text = std::fs::read_to_string(app_dir.join("sessions").join(format!("{id}.ended")));
    let mark: Value = serde_json::from_str(&text.ok()?).ok()?;
    let pids = mark.get("pids")?.as_array()?;
    Some(
        pids.iter()
            .filter_map(Value::as_u64)
            .filter_map(|p| u32::try_from(p).ok())
            .collect(),
    )
}

/// Whether process `pid`, started at `started` (s since 1970), is a run of session `id`
/// that ended: a mark newer than its start (so a pid reused after `/exit` cannot bring it
/// back), naming this process when it names any. A session resumed in a second process
/// whose copy ended leaves the first one running (owner's note 29).
pub fn ended_process(app_dir: &Path, id: &str, started: Option<f64>, pid: Option<u32>) -> bool {
    let Some(t) = ended_at(app_dir, id) else {
        return false;
    };
    if started.is_some_and(|s| t <= s) {
        return false;
    }
    ended_pids(app_dir, id).is_none_or(|pids| pid.is_some_and(|p| pids.contains(&p)))
}

/// True when a live file's session has ended (see [`ended_process`]).
fn ended_since_start(app_dir: &Path, id: &str, d: &Value) -> bool {
    let started = d
        .get("startedAt")
        .and_then(Value::as_f64)
        .map(|ms| ms / 1000.0);
    let pid = d
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|p| u32::try_from(p).ok());
    ended_process(app_dir, id, started, pid)
}

/// This process's ancestors, nearest first, at most `depth`: the hook writes them in an
/// ended mark, since the Claude Code process that ran it is one of them, with or without
/// a shell between (owner's note 29).
pub fn ancestors(depth: usize) -> Vec<u32> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut out = Vec::new();
    let Ok(mut pid) = sysinfo::get_current_pid() else {
        return out;
    };
    let mut system = System::new();
    while out.len() < depth {
        let what = ProcessesToUpdate::Some(&[pid]);
        system.refresh_processes_specifics(what, true, ProcessRefreshKind::nothing());
        let Some(parent) = system.process(pid).and_then(|p| p.parent()) else {
            break;
        };
        out.push(parent.as_u32());
        pid = parent;
    }
    out
}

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
    app_dir: PathBuf,
    session_id: String,
    file: Option<PathBuf>,
}

impl StatusReader {
    /// A reader for `session_id` under `<claude dir>/sessions`, and its ended mark under
    /// `<app dir>/sessions`.
    pub fn new(dirs: &Dirs, session_id: &str) -> Self {
        Self {
            sessions_dir: dirs.claude.join("sessions"),
            app_dir: dirs.app.clone(),
            session_id: session_id.to_string(),
            file: None,
        }
    }

    /// The status now: from Claude Code's file when there is one with a live process,
    /// else inferred from the log; not running, never inferred, once the session ended
    /// (follow plan FLW-2: an `/exit`ed session whose last event is an answer showed
    /// "your turn" for ever).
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
        let (app, id) = (&self.app_dir, &self.session_id);
        match found {
            // a process that started after the mark (a resume) runs
            Some(Live::Running(d)) if !ended_since_start(app, id, &d) => interpret(&d),
            Some(Live::Running(_) | Live::Dead) => LiveStatus::default(),
            None if ended_at(app, id).is_some() => LiveStatus::default(),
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
    /// The Claude Code process (a `/clear` keeps it and changes the id).
    pub pid: Option<u32>,
    /// Its log exists: a session gets one at its first prompt; `claude --resume`'s picker
    /// runs under a temporary id that never has one (owner's note 34). The board asks
    /// about a session, and gives it a tab, only once it has a log.
    pub has_log: bool,
}

/// Every Claude Code session running now (`<claude dir>/sessions/<pid>.json` with a live
/// pid, and no ended mark newer than its start), newest start first, one per session id
/// Whether session `id`, started in `cwd`, has a log yet: where Claude Code writes it
/// (`projects/<the folder, encoded>/<id>.jsonl`), or where the hook's pointer says.
fn has_log(dirs: &Dirs, id: &str, cwd: Option<&str>) -> bool {
    let by_folder = cwd.is_some_and(|c| {
        let folder = super::locator::encode_project(Path::new(c));
        dirs.claude
            .join("projects")
            .join(folder)
            .join(format!("{id}.jsonl"))
            .exists()
    });
    by_folder
        || std::fs::read(dirs.app.join("sessions").join(format!("{id}.json")))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|p| p.get("transcript_path")?.as_str().map(PathBuf::from))
            .is_some_and(|t| t.exists())
}

/// (the newest file's).
pub fn live_sessions(dirs: &Dirs) -> Vec<LiveSession> {
    let mut out: Vec<(i64, LiveSession)> = Vec::new();
    for path in json_files(&dirs.claude.join("sessions")) {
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
        if !alive || ended_since_start(&dirs.app, id, &d) {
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
            pid: live.pid,
            has_log: has_log(dirs, id, d.get("cwd").and_then(Value::as_str)),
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
