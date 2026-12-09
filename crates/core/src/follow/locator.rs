//! Find the session log to follow, scoped to a project folder (PLAN 7.2).
//!
//! For project P, a session belongs to P when it was started with `cwd` = P. Sources,
//! in order, each giving candidates with a start time and an activity time:
//!
//! 1. pointer files `<app dir>/sessions/<session-id>.json` written by the hook;
//! 2. live processes `<claude dir>/sessions/<pid>.json` whose pid is alive;
//! 3. the `.jsonl` files in P's log folder `<claude dir>/projects/<encoded P>/`.
//!
//! On the first lookup the most recently active candidate wins. After that the choice
//! is sticky: it switches only to a session that started (or resumed) after the
//! current one was picked, so two sessions writing at once do not make it flap, and
//! sessions in other projects never take over. When P has no sessions, the parent
//! folders are tried (started in `P/src`, it still finds P). A session the hook saw end
//! (`<app dir>/sessions/<id>.ended`) is picked only when nothing else is there, and never
//! switched to.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::status::{ended_at, ended_process, pid_alive};
use crate::paths::{Dirs, mtime, now_secs, slash, times};

/// Seconds between looks for a project's log folder under another name.
const SCAN_EVERY: f64 = 30.0;
/// Seconds between sweeps of pointers whose log is gone.
const SWEEP_EVERY: f64 = 3600.0;
/// A pointer whose log is gone is removed once it is this old (a new session's log
/// appears only at its first prompt).
const POINTER_KEEP: f64 = 86_400.0;
/// An ended mark is removed once it is this old (or with its pointer).
const MARK_KEEP: f64 = 7.0 * 86_400.0;

/// What a pointer file says, parsed once per write.
#[derive(Debug, Clone, Default)]
struct Pointer {
    cwd: Option<String>,
    transcript: Option<PathBuf>,
    session_id: Option<String>,
    /// Written at a later turn of a session started before the hook (`"late": true`):
    /// its mtime is not the session's start.
    late: bool,
}

impl Pointer {
    fn read(path: &Path) -> Self {
        let Some(d) = read_json(path) else {
            return Self::default();
        };
        let text = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_string);
        Self {
            cwd: text("cwd"),
            transcript: text("transcript_path").map(PathBuf::from),
            session_id: text("session_id"),
            late: d.get("late").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}

/// Where a session was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A pointer file written by the hook.
    Pointer,
    /// A live Claude Code process.
    Live,
    /// A log file in the project's folder.
    File,
    /// Named by the user (`--session`).
    Explicit,
    /// The newest session anywhere (`any`).
    Any,
}

/// A session log to follow.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Session {
    /// The `.jsonl` log (it may not exist yet).
    pub path: PathBuf,
    /// The session id.
    pub session_id: String,
    /// Where it was found.
    pub source: Source,
    /// When it started or was resumed, in seconds since 1970.
    pub started: f64,
    /// Its last sign of activity, in seconds since 1970.
    pub active: f64,
}

/// What to follow.
#[derive(Debug, Clone)]
pub enum Target {
    /// The session of a project folder.
    Project(PathBuf),
    /// The newest session anywhere.
    Any,
    /// A session id or log path.
    Explicit(String),
}

/// Claude Code's project-folder name: every character outside `[A-Za-z0-9-]` is `-`.
pub fn encode_project(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// A file's (creation, modification) times, from one stat.
type Times = Box<dyn Fn(&Path) -> (f64, f64) + Send>;

/// Picks the session to follow, and notices when a newer one starts.
pub struct Locator {
    dirs: Dirs,
    target: Target,
    clock: Box<dyn Fn() -> f64 + Send>,
    times: Times,
    current: Option<Session>,
    locked_at: f64,
    level: Option<PathBuf>,
    dir_cwd: HashMap<String, String>,
    next_scan: f64,
    /// Pointer files by path: when written, and what they say (review FOL-4).
    pointer_cache: HashMap<PathBuf, (f64, Pointer)>,
    next_sweep: f64,
    /// Claude Code's live files were seen (at least one): `any` then stays on its pick.
    live_seen: bool,
}

/// A Claude Code live file whose process is alive and whose session has not ended.
struct LiveEntry {
    id: String,
    cwd: Option<String>,
    /// When the process started, in seconds since 1970 (0 when unknown).
    started: f64,
    /// When its status last changed, in seconds since 1970 (0 when unknown).
    since: f64,
}

impl Locator {
    /// A locator for `target` in `dirs`.
    pub fn new(dirs: Dirs, target: Target) -> Self {
        Self::with_clock(dirs, target, Box::new(now_secs))
    }

    /// A locator whose idea of "now" is `clock` (tests).
    pub fn with_clock(dirs: Dirs, target: Target, clock: Box<dyn Fn() -> f64 + Send>) -> Self {
        let target = match target {
            Target::Project(p) => Target::Project(crate::paths::canonical(&p).unwrap_or(p)),
            other => other,
        };
        Self {
            dirs,
            target,
            clock,
            times: Box::new(times),
            current: None,
            locked_at: 0.0,
            level: None,
            dir_cwd: HashMap::new(),
            next_scan: 0.0,
            pointer_cache: HashMap::new(),
            next_sweep: 0.0,
            live_seen: false,
        }
    }

    /// The same locator with `birth` as a file's creation time (tests: a file's birth
    /// cannot be set on every system, its modification time can).
    pub fn with_birth(mut self, birth: Box<dyn Fn(&Path) -> f64 + Send>) -> Self {
        self.times = Box::new(move |p| (birth(p), mtime(p)));
        self
    }

    /// The session to follow now. Compare with the previous value to notice a switch.
    pub fn poll(&mut self) -> Option<Session> {
        match self.target.clone() {
            // looked for again while its log does not exist: a session followed as soon as
            // it runs has none until its conversation starts (owner's note 23)
            Target::Explicit(name) => {
                if self.current.as_ref().is_none_or(|c| !c.path.exists()) {
                    self.current = Some(self.explicit(&name));
                }
            }
            Target::Any => self.poll_any(),
            Target::Project(project) => self.poll_project(&project),
        }
        self.current.clone()
    }

    /// The project folder the session was found for (the folder or a parent of it).
    pub fn project(&self) -> Option<PathBuf> {
        match &self.target {
            Target::Project(p) => Some(self.level.clone().unwrap_or_else(|| p.clone())),
            _ => None,
        }
    }

    fn poll_project(&mut self, project: &Path) {
        let mut levels: Vec<PathBuf> = project.ancestors().map(Path::to_path_buf).collect();
        if let Some(level) = &self.level
            && let Some(i) = levels.iter().position(|l| l == level)
        {
            levels.truncate(i + 1); // only this level or more specific ones may take over
        }
        for level in levels {
            let candidates = self.candidates(&level);
            if candidates.is_empty() {
                continue;
            }
            // an ended session (its mark, and no live process started after it) is taken
            // only when nothing else is there, and never switched to (follow plan FLW-2)
            let running: Vec<String> = candidates
                .iter()
                .filter(|s| s.source == Source::Live)
                .map(|s| s.session_id.clone())
                .collect();
            let ended = |s: &Session| {
                !running.contains(&s.session_id)
                    && ended_at(&self.dirs.app, &s.session_id).is_some()
            };
            let (ended, open): (Vec<Session>, Vec<Session>) =
                candidates.into_iter().partition(|s| ended(s));
            let Some(current) = self.current.clone() else {
                let best = open.into_iter().max_by(by_activity);
                let best = best.or_else(|| ended.into_iter().max_by(by_activity));
                self.lock(best.unwrap(), level);
                return;
            };
            let newer = open
                .into_iter()
                .filter(|s| s.started > self.locked_at && s.path != current.path)
                .max_by(|a, b| a.started.total_cmp(&b.started));
            if let Some(best) = newer {
                self.lock(best, level);
                return;
            }
            if self.level.as_ref() == Some(&level) {
                return;
            }
        }
    }

    fn lock(&mut self, session: Session, level: PathBuf) {
        self.locked_at = (self.clock)().max(session.started);
        self.current = Some(session);
        self.level = Some(level);
    }

    fn candidates(&mut self, folder: &Path) -> Vec<Session> {
        let logs_dir = self.project_dir(folder);
        let mut out = self.pointers(folder);
        out.extend(self.live(folder, &logs_dir));
        for path in jsonl_files(&logs_dir) {
            let session_id = stem(&path);
            let (started, active) = (self.times)(&path);
            out.push(Session {
                started,
                active,
                session_id,
                source: Source::File,
                path,
            });
        }
        out
    }

    /// Every pointer file: when it was written, and what it says. A file is parsed again
    /// only when its mtime changes; once an hour, pointers whose log is gone and that are
    /// a day old are removed (the hook writes one per session).
    fn read_pointers(&mut self) -> Vec<(f64, Pointer)> {
        let files = json_files(&self.dirs.app.join("sessions"));
        let now = (self.clock)();
        let sweep = now >= self.next_sweep;
        if sweep {
            self.next_sweep = now + SWEEP_EVERY;
        }
        let mut out = Vec::with_capacity(files.len());
        for file in &files {
            let written = mtime(file);
            let pointer = match self.pointer_cache.get(file) {
                Some((t, p)) if *t == written => p.clone(),
                _ => {
                    let p = Pointer::read(file);
                    self.pointer_cache
                        .insert(file.clone(), (written, p.clone()));
                    p
                }
            };
            // whether its log is gone: a stat, so only in the hourly sweep and for a pointer
            // old enough to go (it was asked of every pointer on every poll; review FOL-18)
            let gone = || pointer.transcript.as_ref().is_some_and(|t| !t.exists());
            if sweep && written < now - POINTER_KEEP && gone() && std::fs::remove_file(file).is_ok()
            {
                // its ended mark goes with it
                let _ = std::fs::remove_file(file.with_extension("ended"));
                self.pointer_cache.remove(file);
                continue;
            }
            out.push((written, pointer));
        }
        self.pointer_cache.retain(|k, _| files.contains(k));
        if sweep {
            for mark in files_with(&self.dirs.app.join("sessions"), "ended") {
                if mtime(&mark) < now - MARK_KEEP {
                    let _ = std::fs::remove_file(mark);
                }
            }
        }
        out
    }

    /// Pointer files whose `cwd` is this folder.
    fn pointers(&mut self, folder: &Path) -> Vec<Session> {
        // `\` or `/` (Windows takes both): compared with `/` (paths::slash)
        let folder = slash(&folder.to_string_lossy());
        let mut out = Vec::new();
        for (t, p) in self.read_pointers() {
            if p.cwd.as_deref().map(slash).as_deref() != Some(&*folder) {
                continue;
            }
            let Some(path) = p.transcript else { continue };
            // a late pointer was written at a later turn: the session started when its log
            // was born, and was last active when the log was written
            let (started, active) = if p.late {
                (self.times)(&path)
            } else {
                (t, t.max(mtime(&path)))
            };
            out.push(Session {
                session_id: p.session_id.unwrap_or_else(|| stem(&path)),
                source: Source::Pointer,
                started,
                active,
                path,
            });
        }
        out
    }

    /// Claude Code's live files with a live process and no ended mark newer than its
    /// start (a pid reused after `/exit` does not bring a session back), any folder.
    fn live_entries(&mut self) -> Vec<LiveEntry> {
        let files = json_files(&self.dirs.claude.join("sessions"));
        self.live_seen |= !files.is_empty();
        let mut out = Vec::new();
        for file in files {
            let Some(d) = read_json(&file) else { continue };
            let Some(id) = d
                .get("sessionId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let pid = d
                .get("pid")
                .and_then(Value::as_u64)
                .and_then(|p| u32::try_from(p).ok());
            if !pid.is_some_and(pid_alive) {
                continue;
            }
            let ms = |k: &str| d.get(k).and_then(Value::as_f64).map(|ms| ms / 1000.0);
            let started = ms("startedAt").unwrap_or(0.0);
            // ended after this process started, by this process: `/exit`ed (a pid reused
            // later started after; a resumed copy that ended is another process, note 29)
            if ended_process(&self.dirs.app, id, Some(started), pid) {
                continue;
            }
            out.push(LiveEntry {
                id: id.to_string(),
                cwd: d.get("cwd").and_then(Value::as_str).map(str::to_string),
                started,
                since: ms("statusUpdatedAt")
                    .or_else(|| ms("updatedAt"))
                    .unwrap_or(0.0),
            });
        }
        out
    }

    /// Live Claude Code processes started in this folder.
    fn live(&mut self, folder: &Path, logs_dir: &Path) -> Vec<Session> {
        let folder = slash(&folder.to_string_lossy());
        let entries = self.live_entries();
        let here = entries
            .into_iter()
            .filter(|e| e.cwd.as_deref().map(slash).as_deref() == Some(&*folder));
        here.map(|e| {
            let path = logs_dir.join(format!("{}.jsonl", e.id));
            Session {
                active: e.started.max(mtime(&path)),
                started: e.started,
                session_id: e.id,
                source: Source::Live,
                path,
            }
        })
        .collect()
    }

    /// The sessions running now, any folder: each one's log is its pointer's when there
    /// is one, else its folder's `<id>.jsonl`; active when its log was written or its
    /// status changed, whichever is later.
    fn running(&mut self, pointers: &[(f64, Pointer)]) -> Vec<Session> {
        let mut out: Vec<Session> = Vec::new();
        for e in self.live_entries() {
            let pointed = pointers
                .iter()
                .find(|(_, p)| p.session_id.as_deref() == Some(&*e.id))
                .and_then(|(_, p)| p.transcript.clone());
            let path = match (pointed, &e.cwd) {
                (Some(path), _) => path,
                (None, Some(cwd)) => self
                    .project_dir(Path::new(cwd))
                    .join(format!("{}.jsonl", e.id)),
                (None, None) => continue,
            };
            let session = Session {
                active: mtime(&path).max(e.since),
                started: e.started,
                session_id: e.id,
                source: Source::Any,
                path,
            };
            match out.iter_mut().find(|s| s.session_id == session.session_id) {
                Some(seen) if by_activity(&session, seen).is_gt() => *seen = session,
                Some(_) => {}
                None => out.push(session),
            }
        }
        out
    }

    /// Where Claude Code keeps this folder's logs: the encoded name, or, when no folder
    /// has that name, the folder whose logs record this folder as their `cwd`.
    fn project_dir(&mut self, folder: &Path) -> PathBuf {
        let projects = self.dirs.claude.join("projects");
        let encoded = projects.join(encode_project(folder));
        if encoded.is_dir() {
            return encoded;
        }
        let now = (self.clock)();
        if now >= self.next_scan {
            self.next_scan = now + SCAN_EVERY;
            self.learn_cwds(&projects);
        }
        let want = slash(&folder.to_string_lossy());
        let found = self.dir_cwd.iter().find(|(_, cwd)| slash(cwd) == want);
        found.map_or(encoded, |(name, _)| projects.join(name))
    }

    fn learn_cwds(&mut self, projects: &Path) {
        let Ok(entries) = std::fs::read_dir(projects) else {
            return;
        };
        for sub in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let name = sub
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if self.dir_cwd.contains_key(&name) {
                continue;
            }
            let newest = jsonl_files(&sub)
                .into_iter()
                .map(|l| (mtime(&l), l))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, l)| l);
            if let Some(cwd) = newest.as_deref().and_then(first_cwd) {
                self.dir_cwd.insert(name, cwd);
            }
        }
    }

    fn explicit(&self, name: &str) -> Session {
        let mut path = PathBuf::from(name);
        if path.extension().is_none_or(|e| e != "jsonl") && !path.exists() {
            let projects = self.dirs.claude.join("projects");
            let hit = subdirs(&projects)
                .into_iter()
                .map(|d| d.join(format!("{name}.jsonl")))
                .find(|p| p.exists())
                .or_else(|| self.by_prefix(&projects, name));
            if let Some(hit) = hit {
                path = hit;
            }
        }
        let (started, active) = (self.times)(&path);
        Session {
            session_id: stem(&path),
            source: Source::Explicit,
            started,
            active,
            path,
        }
    }

    /// The one log whose id starts with `prefix` (the short ids `ccboard sessions` shows);
    /// None when no log or several logs match.
    fn by_prefix(&self, projects: &Path, prefix: &str) -> Option<PathBuf> {
        if prefix.is_empty() {
            return None;
        }
        let hits: Vec<PathBuf> = subdirs(projects)
            .into_iter()
            .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "jsonl") && stem(p).starts_with(prefix))
            .collect();
        match &hits[..] {
            [one] => Some(one.clone()),
            _ => None,
        }
    }

    /// The session the user most likely means (follow plan FLW-3): the first look takes
    /// the running session most recently active (Claude Code's live files). With none
    /// running, the newest pointer, unless a log was born after that pointer and written
    /// after its session (a pointer outlives its session: the hook removed, a session
    /// started without it); with no pointer, the newest log; an ended session (the hook's
    /// mark) only when nothing else is there.
    ///
    /// After that, when Claude Code writes live files, `any` stays on its pick: moving to
    /// another session is the window's choice (FLW-4, FLW-5). Without live files (an older
    /// Claude Code) it is sticky as in `poll_project`: only a pointer written, or a log
    /// born, after the current session was picked takes over, so sessions writing at once
    /// never make it flap (review FOL-1).
    fn poll_any(&mut self) {
        let pointers = self.read_pointers();
        let first = self.current.is_none();
        if first {
            let running = self.running(&pointers);
            if let Some(best) = running.into_iter().max_by(by_activity) {
                self.pick_any(best.path, best.started);
                return;
            }
        } else {
            // after the pick only whether live files exist matters, asked until seen
            if !self.live_seen {
                self.live_seen = !json_files(&self.dirs.claude.join("sessions")).is_empty();
            }
            if self.live_seen {
                return;
            }
        }
        let app = self.dirs.app.clone();
        let ended = |id: &str| first && ended_at(&app, id).is_some();
        // every pointer: (path, written, active, ended); a late one was written at a later
        // turn, so its session started when its log was born
        let mut pointers: Vec<(PathBuf, f64, f64, bool)> = pointers
            .into_iter()
            .filter_map(|(written, p)| {
                let path = p.transcript?;
                let id = p.session_id.unwrap_or_else(|| stem(&path));
                let (born, last) = (self.times)(&path);
                let written = if p.late { born } else { written };
                // when the hook wrote it, or when its session last wrote: whichever is later
                Some((path, written, written.max(last), ended(&id)))
            })
            .collect();
        // every log: (path, born, written, ended)
        let mut logs: Vec<(PathBuf, f64, f64, bool)> = subdirs(&self.dirs.claude.join("projects"))
            .into_iter()
            .flat_map(|d| jsonl_files(&d))
            .map(|l| {
                let (born, written) = (self.times)(&l);
                let gone = ended(&stem(&l));
                (l, born, written, gone)
            })
            .collect();
        // an ended session only when it is the only kind
        if pointers.iter().chain(&logs).any(|x| !x.3) {
            pointers.retain(|x| !x.3);
            logs.retain(|x| !x.3);
        }
        let pointer = pointers
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(path, written, active, _)| (path, written, active));
        let newest_written = |logs: &mut dyn Iterator<Item = &(PathBuf, f64, f64, bool)>| {
            logs.max_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(l, born, _, _)| (l.clone(), *born))
        };
        let found = if first {
            match pointer {
                Some((path, written, active)) => {
                    let mut later = logs.iter().filter(|l| l.1 > written && l.2 > active);
                    newest_written(&mut later).or(Some((path, written)))
                }
                None => newest_written(&mut logs.iter()),
            }
        } else {
            let locked = self.locked_at;
            let pointer = pointer
                .filter(|p| p.1 > locked)
                .map(|(path, written, _)| (path, written));
            let log = logs
                .iter()
                .filter(|l| l.1 > locked)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(l, born, _, _)| (l.clone(), *born));
            [pointer, log]
                .into_iter()
                .flatten()
                .max_by(|a, b| a.1.total_cmp(&b.1))
        };
        if let Some((path, started)) = found {
            self.pick_any(path, started);
        }
    }

    fn pick_any(&mut self, path: PathBuf, started: f64) {
        if self.current.as_ref().is_none_or(|c| c.path != path) {
            self.locked_at = (self.clock)().max(started);
            self.current = Some(Session {
                session_id: stem(&path),
                source: Source::Any,
                started,
                active: mtime(&path),
                path,
            });
        }
    }
}

fn by_activity(a: &Session, b: &Session) -> std::cmp::Ordering {
    a.active
        .total_cmp(&b.active)
        .then(a.started.total_cmp(&b.started))
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn read_json(path: &Path) -> Option<Value> {
    let d: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    d.is_object().then_some(d)
}

fn files_with(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let paths = entries.flatten().map(|e| e.path());
    paths
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == ext))
        .collect()
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    files_with(dir, "json")
}

fn jsonl_files(dir: &Path) -> Vec<PathBuf> {
    files_with(dir, "jsonl")
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect()
}

/// The `cwd` recorded in the first 50 lines of a session log.
fn first_cwd(log: &Path) -> Option<String> {
    let file = std::fs::File::open(log).ok()?;
    for line in BufReader::new(file).split(b'\n').take(50) {
        let line = line.ok()?;
        if !line.windows(5).any(|w| w == b"\"cwd\"") {
            continue;
        }
        let d: Value = serde_json::from_slice(&line).ok()?;
        return d.get("cwd").and_then(Value::as_str).map(str::to_string);
    }
    None
}

/// Folders of the most recently active sessions (the `cwd` in their logs), newest first.
pub fn recent_projects(claude_dir: &Path, limit: usize) -> Vec<String> {
    let logs: Vec<PathBuf> = subdirs(&claude_dir.join("projects"))
        .iter()
        .flat_map(|d| jsonl_files(d))
        .collect();
    // one stat per log, not two per comparison (review FOL-4)
    let mut logs: Vec<(f64, PathBuf)> = logs.into_iter().map(|l| (mtime(&l), l)).collect();
    logs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let logs = logs.into_iter().map(|(_, l)| l);
    let mut out: Vec<String> = Vec::new();
    for log in logs {
        if out.len() >= limit {
            break;
        }
        if let Some(cwd) = first_cwd(&log)
            && !out.contains(&cwd)
        {
            out.push(cwd);
        }
    }
    out
}
