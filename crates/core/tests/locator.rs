//! The session locator, ported from the reference's tests, plus `/clear` and a session
//! without the hook.

mod common;

use std::path::{Path, PathBuf};

use ccboard_core::follow::locator::{Locator, Source, Target, encode_project, recent_projects};
use ccboard_core::paths::Dirs;
use common::{TempDir, set_mtime};
use serde_json::json;

/// "Now" in these tests: every time is set from it, none read from the clock (review FOL-7).
const NOW: f64 = 1_000_000.0;

struct Setup {
    tmp: TempDir,
    dirs: Dirs,
    births: Births,
}

fn setup() -> Setup {
    let tmp = TempDir::new();
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    for d in ["claude/projects", "claude/sessions", "app/sessions"] {
        std::fs::create_dir_all(tmp.join(d)).unwrap();
    }
    Setup {
        tmp,
        dirs,
        births: Births::default(),
    }
}

impl Setup {
    fn folder(&self, name: &str) -> PathBuf {
        let p = self.tmp.join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// A log born and last written at `mtime` (`NOW` when not given); later writes
    /// move its mtime only, as on disk.
    fn log(&self, project: &Path, id: &str, mtime: Option<f64>) -> PathBuf {
        let d = self
            .dirs
            .claude
            .join("projects")
            .join(encode_project(project));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(format!("{id}.jsonl"));
        std::fs::write(&p, "{\"type\":\"user\"}\n").unwrap();
        let t = mtime.unwrap_or(NOW);
        set_mtime(&p, t);
        self.births.set(&p, t);
        p
    }

    /// What the hook writes on SessionStart, written at `NOW`.
    fn pointer(&self, project: &Path, log: &Path) {
        let id = log.file_stem().unwrap().to_string_lossy();
        let body = json!({"transcript_path": log, "session_id": id, "cwd": project, "time": NOW});
        let p = self.dirs.app.join("sessions").join(format!("{id}.json"));
        std::fs::write(&p, body.to_string()).unwrap();
        set_mtime(&p, NOW);
    }

    /// A locator a minute before `NOW`, so files made at `NOW` are newer than its pick.
    fn locator(&self, target: Target) -> Locator {
        self.locator_at(target, NOW - 60.0, &self.births)
    }
}

/// Files' births as the test sets them; a file not named here was born at its mtime.
#[derive(Clone, Default)]
struct Births(std::sync::Arc<std::sync::Mutex<std::collections::HashMap<PathBuf, f64>>>);

impl Births {
    fn set(&self, path: &Path, t: f64) {
        self.0.lock().unwrap().insert(path.to_path_buf(), t);
    }
}

impl Setup {
    /// A locator whose "now" is `now` and whose file births are `births`: every time it
    /// reads is one the test set (no clock, no file system's own birth time).
    fn locator_at(&self, target: Target, now: f64, births: &Births) -> Locator {
        let births = births.clone();
        Locator::with_clock(self.dirs.clone(), target, Box::new(move || now)).with_birth(Box::new(
            move |p| {
                let known = births.0.lock().unwrap().get(p).copied();
                known.unwrap_or_else(|| ccboard_core::paths::mtime(p))
            },
        ))
    }

    /// A log born at `born` and last written at `written`.
    fn log_at(
        &self,
        project: &Path,
        id: &str,
        births: &Births,
        born: f64,
        written: f64,
    ) -> PathBuf {
        let p = self.log(project, id, Some(written));
        births.set(&p, born);
        p
    }

    /// What the hook writes on SessionStart, written at `t`.
    fn pointer_at(&self, project: &Path, log: &Path, t: f64) {
        self.pointer(project, log);
        let id = log.file_stem().unwrap().to_string_lossy();
        set_mtime(
            &self.dirs.app.join("sessions").join(format!("{id}.json")),
            t,
        );
    }
}

fn project(p: &Path) -> Target {
    Target::Project(p.to_path_buf())
}

#[test]
fn encoding_matches_claude_code() {
    assert_eq!(
        encode_project(Path::new("/Users/x/Desktop/claude_visual")),
        "-Users-x-Desktop-claude-visual"
    );
    assert_eq!(
        encode_project(Path::new("/Users/x/Library/Application Support/C")),
        "-Users-x-Library-Application-Support-C"
    );
}

#[test]
fn nothing_found() {
    let s = setup();
    assert!(s.locator(project(&s.folder("proj"))).poll().is_none());
}

#[test]
fn most_recently_active_file_wins_at_start_without_a_hook() {
    let s = setup();
    let a = s.folder("A");
    let old = s.log(&a, "old", Some(NOW - 3600.0));
    let new = s.log(&a, "new", Some(NOW - 60.0));
    let found = s.locator(project(&a)).poll().unwrap();
    assert_eq!((found.path, found.source), (new, Source::File));
    assert!(old.exists());
}

#[test]
fn other_projects_never_take_over() {
    let s = setup();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let sa = s.log(&a, "a1", Some(NOW - 60.0));
    let mut loc = s.locator(project(&a));
    assert_eq!(loc.poll().unwrap().path, sa);
    let sb = s.log(&b, "b1", None);
    s.pointer(&b, &sb);
    assert_eq!(loc.poll().unwrap().path, sa);
}

#[test]
fn switches_when_new_session_starts_in_same_project() {
    let s = setup();
    let a = s.folder("A");
    let first = s.log(&a, "s1", Some(NOW - 120.0));
    let mut loc = s.locator_at(project(&a), 0.0, &s.births);
    assert_eq!(loc.poll().unwrap().path, first);
    let second = s.log(&a, "s2", None);
    assert_eq!(loc.poll().unwrap().path, second);
}

#[test]
fn activity_in_old_session_does_not_flap() {
    let s = setup();
    let a = s.folder("A");
    let s1 = s.log(&a, "s1", Some(NOW - 3600.0));
    let s2 = s.log(&a, "s2", Some(NOW - 60.0));
    let mut loc = s.locator(project(&a));
    assert_eq!(loc.poll().unwrap().path, s2);
    set_mtime(&s1, NOW); // s1 gets a write
    assert_eq!(loc.poll().unwrap().path, s2);
}

#[test]
fn pointer_for_resumed_session_switches() {
    let s = setup();
    let a = s.folder("A");
    let old = s.log(&a, "old", Some(NOW - 3600.0));
    let cur = s.log(&a, "cur", Some(NOW - 10.0));
    let mut loc = s.locator(project(&a));
    assert_eq!(loc.poll().unwrap().path, cur);
    s.pointer(&a, &old); // `claude --resume old` fired the hook
    let found = loc.poll().unwrap();
    assert_eq!((found.path, found.source), (old, Source::Pointer));
}

#[test]
fn clear_starts_a_new_file_and_pointer() {
    let s = setup();
    let a = s.folder("A");
    let first = s.log(&a, "before-clear", Some(NOW - 30.0));
    s.pointer_at(&a, &first, NOW - 20.0);
    let mut loc = s.locator(project(&a));
    assert_eq!(loc.poll().unwrap().path, first);
    let fresh = s
        .dirs
        .claude
        .join("projects")
        .join(encode_project(&a))
        .join("after-clear.jsonl");
    s.pointer_at(&a, &fresh, NOW); // /clear: a new session id; its log does not exist yet
    let found = loc.poll().unwrap();
    assert_eq!(
        (found.path, found.session_id.as_str()),
        (fresh, "after-clear")
    );
}

#[test]
fn pointer_to_not_yet_created_log() {
    let s = setup();
    let a = s.folder("A");
    let future = s
        .dirs
        .claude
        .join("projects")
        .join(encode_project(&a))
        .join("fresh.jsonl");
    s.pointer(&a, &future);
    let found = s.locator(project(&a)).poll().unwrap();
    assert_eq!((found.path, found.source), (future, Source::Pointer));
}

#[test]
fn live_session_file() {
    let s = setup();
    let a = s.folder("A");
    s.log(&a, "old", Some(NOW - 3600.0));
    let live = json!({"pid": std::process::id(), "sessionId": "live1", "cwd": a,
                      "startedAt": (NOW * 1000.0) as u64});
    std::fs::write(s.dirs.claude.join("sessions/1.json"), live.to_string()).unwrap();
    let found = s.locator(project(&a)).poll().unwrap();
    assert_eq!(
        (found.session_id.as_str(), found.source),
        ("live1", Source::Live)
    );
}

#[test]
fn dead_live_session_is_ignored() {
    let s = setup();
    let a = s.folder("A");
    let old = s.log(&a, "old", Some(NOW - 3600.0));
    let dead = json!({"pid": 999_999_999u32, "sessionId": "dead", "cwd": a,
                      "startedAt": (NOW * 1000.0) as u64});
    std::fs::write(s.dirs.claude.join("sessions/1.json"), dead.to_string()).unwrap();
    assert_eq!(s.locator(project(&a)).poll().unwrap().path, old);
}

#[test]
fn subfolder_walks_up_to_project() {
    let s = setup();
    let a = s.folder("A");
    let src = s.folder("A/src");
    let log = s.log(&a, "s1", None);
    let mut loc = s.locator(project(&src));
    assert_eq!(loc.poll().unwrap().path, log);
    assert_eq!(loc.project(), Some(a));
}

#[test]
fn any_follows_the_newest_pointer() {
    let s = setup();
    let (a, b) = (s.folder("A"), s.folder("B"));
    s.log(&a, "a1", None);
    let sb = s.log(&b, "b1", Some(NOW - 600.0));
    s.pointer(&b, &sb);
    assert_eq!(s.locator(Target::Any).poll().unwrap().path, sb);
}

#[test]
fn any_leaves_a_stale_pointer_for_a_newer_log() {
    // review 2026-12-02: a pointer outlives its session (the hook removed afterwards, or
    // the log deleted); a log written since then is the live one
    let s = setup();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let sb = s.log(&b, "b1", Some(NOW - 3600.0));
    s.pointer(&b, &sb);
    set_mtime(&s.dirs.app.join("sessions").join("b1.json"), NOW - 3000.0);
    let sa = s.log(&a, "a1", Some(NOW - 5.0));
    assert_eq!(s.locator(Target::Any).poll().unwrap().path, sa);
}

#[test]
fn any_without_pointers_takes_the_newest_log() {
    let s = setup();
    let (a, b) = (s.folder("A"), s.folder("B"));
    s.log(&a, "a1", Some(NOW - 600.0));
    let sb = s.log(&b, "b1", Some(NOW - 5.0));
    assert_eq!(s.locator(Target::Any).poll().unwrap().path, sb);
}

#[test]
fn explicit_session_id() {
    let s = setup();
    let p = s.log(&s.folder("A"), "abc123", None);
    let found = s.locator(Target::Explicit("abc123".into())).poll().unwrap();
    assert_eq!((found.path, found.source), (p.clone(), Source::Explicit));
    // the short id `ccboard sessions` shows is enough when one log starts with it
    let short = s.locator(Target::Explicit("abc1".into())).poll().unwrap();
    assert_eq!(short.path, p);
    s.log(&s.folder("B"), "abc999", None);
    let both = s.locator(Target::Explicit("abc".into())).poll().unwrap();
    assert_ne!(both.path, p, "two logs start with abc: no guess");
}

#[test]
fn project_folder_under_another_name_is_found_by_cwd() {
    let s = setup();
    let proj = s.folder("work/app");
    let d = s.dirs.claude.join("projects/named-some-other-way");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("s1.jsonl"),
        format!("{}\n", json!({"type": "user", "cwd": proj})),
    )
    .unwrap();
    set_mtime(&d.join("s1.jsonl"), NOW);
    let found = s.locator(project(&proj)).poll();
    assert_eq!(found.map(|f| f.path), Some(d.join("s1.jsonl")));
    assert!(s.locator(project(&s.folder("elsewhere"))).poll().is_none());
    assert_eq!(
        recent_projects(&s.dirs.claude, 3),
        [proj.to_string_lossy().into_owned()]
    );
}

#[test]
fn any_holds_the_pointer_while_two_hooked_sessions_write() {
    // review FOL-1: A (older pointer) and B (newest pointer) both working; each write by
    // A made `any` switch to A and the next write by B switch back, a whole log each time
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let la = s.log_at(&a, "a1", &b_, 100.0, 150.0);
    let lb = s.log_at(&b, "b1", &b_, 200.0, 250.0);
    s.pointer_at(&a, &la, 110.0);
    s.pointer_at(&b, &lb, 210.0);
    let mut loc = s.locator_at(Target::Any, 260.0, &b_);
    assert_eq!(loc.poll().unwrap().path, lb);
    for i in 0..10 {
        let t = 300.0 + 2.0 * f64::from(i);
        set_mtime(&la, t);
        assert_eq!(loc.poll().unwrap().path, lb, "poll {i}: A wrote");
        set_mtime(&lb, t + 1.0);
        assert_eq!(loc.poll().unwrap().path, lb, "poll {i}: B wrote");
    }
}

#[test]
fn any_takes_a_fresh_log_without_a_pointer_once() {
    // review FOL-1: a session started without the hook after the newest pointer wins,
    // and keeps the board while the hooked session goes on writing
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let lb = s.log_at(&b, "b1", &b_, 200.0, 250.0);
    s.pointer_at(&b, &lb, 210.0);
    let mut loc = s.locator_at(Target::Any, 260.0, &b_);
    assert_eq!(loc.poll().unwrap().path, lb);
    let fresh = s.log_at(&a, "a1", &b_, 500.0, 501.0);
    assert_eq!(loc.poll().unwrap().path, fresh);
    for i in 0..10 {
        let t = 600.0 + 2.0 * f64::from(i);
        set_mtime(&lb, t);
        assert_eq!(loc.poll().unwrap().path, fresh, "poll {i}: B wrote");
        set_mtime(&fresh, t + 1.0);
        assert_eq!(
            loc.poll().unwrap().path,
            fresh,
            "poll {i}: the fresh one wrote"
        );
    }
}

#[test]
fn any_without_pointers_is_sticky() {
    // review FOL-1: with no pointer, the newest log won every poll, so two busy sessions
    // without the hook flapped; now only a log born after the pick takes over
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let la = s.log_at(&a, "a1", &b_, 100.0, 150.0);
    let lb = s.log_at(&b, "b1", &b_, 200.0, 250.0);
    let mut loc = s.locator_at(Target::Any, 260.0, &b_);
    assert_eq!(loc.poll().unwrap().path, lb);
    for i in 0..10 {
        let t = 300.0 + 2.0 * f64::from(i);
        set_mtime(&la, t);
        assert_eq!(loc.poll().unwrap().path, lb, "poll {i}: A wrote");
        set_mtime(&lb, t + 1.0);
    }
    let fresh = s.log_at(&a, "a2", &b_, 400.0, 401.0);
    assert_eq!(loc.poll().unwrap().path, fresh);
    set_mtime(&lb, 500.0);
    assert_eq!(loc.poll().unwrap().path, fresh);
}

#[test]
fn pointers_of_logs_long_gone_are_swept() {
    // review FOL-4: the hook writes one pointer per session and nothing removed them, so
    // every poll read thousands; one whose log is gone and that is a day old goes
    let s = setup();
    let b_ = Births::default();
    let a = s.folder("A");
    let now = 1_000_000.0;
    let kept_log = s.log_at(&a, "kept", &b_, 1_000.0, 2_000.0);
    let gone = s.dirs.claude.join("projects").join("gone.jsonl");
    let unborn = s.dirs.claude.join("projects").join("unborn.jsonl");
    s.pointer_at(&a, &kept_log, 1_000.0); // its log is there
    s.pointer_at(&a, &gone, 1_000.0); // its log is gone, long ago
    s.pointer_at(&a, &unborn, now - 60.0); // a new session before its first prompt
    let pointer = |id: &str| s.dirs.app.join("sessions").join(format!("{id}.json"));
    s.locator_at(Target::Any, now, &b_).poll();
    assert!(!pointer("gone").exists());
    assert!(pointer("kept").exists() && pointer("unborn").exists());
}

#[test]
fn pointers_are_parsed_again_only_when_written() {
    // review FOL-4: each poll opened and parsed every pointer; they are kept by mtime
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let la = s.log_at(&a, "a1", &b_, 100.0, 150.0);
    let other = s.log_at(&b, "b1", &b_, 100.0, 150.0);
    let p = s.dirs.app.join("sessions").join("x.json");
    let point = |cwd: &Path, t: f64| {
        let body = json!({"transcript_path": other, "session_id": "b1", "cwd": cwd});
        std::fs::write(&p, body.to_string()).unwrap();
        set_mtime(&p, t);
    };
    point(&b, 200.0); // a pointer for B: nothing for A
    let mut loc = s.locator_at(project(&a), 50.0, &b_);
    assert_eq!(loc.poll().unwrap().path, la);
    // the same file now names A, with the same mtime: still the parsed one in memory
    point(&a, 200.0);
    assert_eq!(loc.poll().unwrap().path, la, "the cached pointer");
    // written again: read again, and a pointer newer than the pick takes over
    set_mtime(&p, 250.0);
    assert_eq!(loc.poll().unwrap().path, other);
}
