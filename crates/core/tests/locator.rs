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

    /// What the hook writes on SessionEnd for `id`, at `t`.
    fn ended(&self, id: &str, t: f64) {
        let mark = self.dirs.app.join("sessions").join(format!("{id}.ended"));
        std::fs::write(&mark, format!("{t}\n")).unwrap();
        set_mtime(&mark, t);
    }

    /// What the hook writes on Notification or Stop for a session that has no pointer
    /// (`"late": true`), at `t`.
    fn late_pointer(&self, project: &Path, log: &Path, t: f64) {
        let id = log.file_stem().unwrap().to_string_lossy();
        let body = json!({"transcript_path": log, "session_id": id, "cwd": project, "time": t, "late": true});
        let p = self.dirs.app.join("sessions").join(format!("{id}.json"));
        std::fs::write(&p, body.to_string()).unwrap();
        set_mtime(&p, t);
    }

    /// Claude Code's live file for `id` in `cwd`, run by this test's own process.
    fn running(&self, id: &str, cwd: &Path, started: f64) {
        let live = json!({"pid": std::process::id(), "sessionId": id, "cwd": cwd,
                          "startedAt": (started * 1000.0) as u64});
        let file = self.dirs.claude.join("sessions").join(format!("{id}.json"));
        std::fs::write(file, live.to_string()).unwrap();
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
fn an_explicit_session_whose_log_comes_later_is_found_then() {
    // owner's note 23: the board follows a new session by its id as soon as it runs, and
    // Claude Code writes the log only once the conversation starts; the id was resolved
    // once, to a path that never exists, so nothing was ever read
    let s = setup();
    let mut locator = s.locator(Target::Explicit("fresh1".into()));
    let before = locator.poll().unwrap();
    assert!(!before.path.exists(), "no log yet: {:?}", before.path);
    let p = s.log(&s.folder("A"), "fresh1", None);
    let after = locator.poll().unwrap();
    assert_eq!(
        (after.path, after.session_id),
        (p.clone(), "fresh1".to_string())
    );
    // found once, it stays: another log starting with the id does not move it
    s.log(&s.folder("B"), "fresh1", None);
    assert_eq!(locator.poll().unwrap().path, p);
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

#[test]
fn an_ended_session_is_not_picked_while_its_process_lives() {
    // follow plan FLW-2: `/exit`ed (the hook's mark), its pid still alive (or reused): the
    // other session of the folder is picked, though the ended one wrote last
    let s = setup();
    let b_ = Births::default();
    let a = s.folder("A");
    s.log_at(&a, "e", &b_, NOW - 200.0, NOW - 10.0);
    let other = s.log_at(&a, "r", &b_, NOW - 300.0, NOW - 50.0);
    s.running("e", &a, NOW - 100.0);
    let pick = |s: &Setup| s.locator_at(project(&a), NOW, &b_).poll().unwrap();
    assert_eq!(pick(&s).session_id, "e", "without the mark");
    s.ended("e", NOW - 5.0);
    assert_eq!(pick(&s).path, other);
    // a mark older than the process's start (a resume in a new process) does not count
    s.ended("e", NOW - 150.0);
    assert_eq!(pick(&s).session_id, "e");
    // a mark naming another process (a resumed copy that ended, owner's note 29): this
    // one still runs; naming this process, it ended
    let mark = s.dirs.app.join("sessions/e.ended");
    std::fs::write(
        &mark,
        json!({"time": NOW - 5.0, "pids": [999_999_998u32]}).to_string(),
    )
    .unwrap();
    set_mtime(&mark, NOW - 5.0);
    assert_eq!(pick(&s).session_id, "e", "another process ended");
    std::fs::write(
        &mark,
        json!({"time": NOW - 5.0, "pids": [std::process::id()]}).to_string(),
    )
    .unwrap();
    set_mtime(&mark, NOW - 5.0);
    assert_eq!(pick(&s).path, other, "this process ended");
    // with nothing else there, the ended one is still followed
    s.ended("e", NOW - 5.0);
    std::fs::remove_file(&other).unwrap();
    assert_eq!(pick(&s).session_id, "e");
}

#[test]
fn an_ended_session_never_takes_over() {
    // follow plan FLW-2: a pointer written after the pick, for a session that has ended
    let s = setup();
    let b_ = Births::default();
    let a = s.folder("A");
    let cur = s.log_at(&a, "cur", &b_, NOW - 120.0, NOW - 60.0);
    let mut loc = s.locator_at(project(&a), NOW - 60.0, &b_);
    assert_eq!(loc.poll().unwrap().path, cur);
    let gone = s.log_at(&a, "gone", &b_, NOW - 30.0, NOW - 20.0);
    s.pointer_at(&a, &gone, NOW - 30.0);
    s.ended("gone", NOW - 10.0);
    assert_eq!(loc.poll().unwrap().path, cur);
}

#[test]
fn a_late_pointer_does_not_look_like_a_new_session() {
    // follow plan FLW-2: the hook writes a pointer at a later turn of a session started
    // before it; its mtime is not the session's start, so `poll_project` stays
    let s = setup();
    let b_ = Births::default();
    let a = s.folder("A");
    let early = s.log_at(&a, "early", &b_, NOW - 3600.0, NOW - 600.0);
    let cur = s.log_at(&a, "cur", &b_, NOW - 120.0, NOW - 60.0);
    let mut loc = s.locator_at(project(&a), NOW - 60.0, &b_);
    assert_eq!(loc.poll().unwrap().path, cur);
    set_mtime(&early, NOW); // the early session's next turn
    s.late_pointer(&a, &early, NOW); // and the hook's Stop
    assert_eq!(loc.poll().unwrap().path, cur);
    // a pointer written at a SessionStart (a resume) is a new session: it takes over
    s.pointer_at(&a, &early, NOW + 1.0);
    assert_eq!(loc.poll().unwrap().path, early);
}

#[test]
fn ended_marks_are_swept_with_their_pointer_or_after_a_week() {
    let s = setup();
    let b_ = Births::default();
    let a = s.folder("A");
    let now = 1_000_000.0;
    let gone = s.dirs.claude.join("projects").join("gone.jsonl");
    s.pointer_at(&a, &gone, 1_000.0); // its log is gone, long ago
    s.ended("gone", 2_000.0);
    s.ended("old", now - 8.0 * 86_400.0); // a week old, no pointer
    s.ended("recent", now - 86_400.0);
    let mark = |id: &str| s.dirs.app.join("sessions").join(format!("{id}.ended"));
    s.locator_at(Target::Any, now, &b_).poll();
    assert!(!mark("gone").exists(), "goes with its pointer");
    assert!(!mark("old").exists(), "a week old");
    assert!(mark("recent").exists());
}

// ---- any: the running session (follow plan FLW-3) ---------------------------------------

impl Setup {
    /// Claude Code's live file for `id` with its status changed at `since`.
    fn running_since(&self, id: &str, cwd: &Path, started: f64, since: f64) {
        let live = json!({"pid": std::process::id(), "sessionId": id, "cwd": cwd,
                          "startedAt": (started * 1000.0) as u64,
                          "statusUpdatedAt": (since * 1000.0) as u64});
        let file = self.dirs.claude.join("sessions").join(format!("{id}.json"));
        std::fs::write(file, live.to_string()).unwrap();
    }

    /// A live file whose process is gone.
    fn dead(&self, id: &str, cwd: &Path) {
        let live = json!({"pid": 999_999_999u32, "sessionId": id, "cwd": cwd,
                          "startedAt": 1_000});
        let file = self.dirs.claude.join("sessions").join(format!("{id}.json"));
        std::fs::write(file, live.to_string()).unwrap();
    }
}

#[test]
fn any_picks_the_running_session_over_an_ended_hooked_one() {
    // note 13, the owner's case: this session started before the hook (no pointer, its
    // log born hours ago) and is writing; another one started after the hook, so it has
    // a pointer written later than this log was born, and it ended (`/exit`). FOL-1 picked
    // the ended one, and a restart picked it again.
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let mine = s.log_at(&a, "mine", &b_, NOW - 7200.0, NOW - 5.0);
    s.running("mine", &a, NOW - 7200.0);
    let hooked = s.log_at(&b, "hooked", &b_, NOW - 600.0, NOW - 60.0);
    s.pointer_at(&b, &hooked, NOW - 600.0);
    s.ended("hooked", NOW - 50.0);
    s.dead("hooked", &b);
    let mut loc = s.locator_at(Target::Any, NOW, &b_);
    assert_eq!(loc.poll().unwrap().path, mine);
    set_mtime(&mine, NOW + 10.0);
    assert_eq!(loc.poll().unwrap().path, mine);
    // a restart: a fresh locator picks it too
    let fresh = s.locator_at(Target::Any, NOW + 20.0, &b_).poll().unwrap();
    assert_eq!((fresh.path, fresh.source), (mine, Source::Any));
}

#[test]
fn any_takes_the_more_recently_active_of_two_running_sessions() {
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let la = s.log_at(&a, "a1", &b_, NOW - 900.0, NOW - 100.0);
    s.pointer_at(&a, &la, NOW - 10.0); // the newest pointer: not what decides
    s.running_since("a1", &a, NOW - 900.0, NOW - 100.0);
    let lb = s.log_at(&b, "b1", &b_, NOW - 3600.0, NOW - 5.0);
    s.running_since("b1", &b, NOW - 3600.0, NOW - 3600.0);
    assert_eq!(s.locator_at(Target::Any, NOW, &b_).poll().unwrap().path, lb);
    // its status changed last (a prompt waiting): a counts as active then
    s.running_since("a1", &a, NOW - 900.0, NOW - 1.0);
    assert_eq!(s.locator_at(Target::Any, NOW, &b_).poll().unwrap().path, la);
}

#[test]
fn a_running_session_is_found_by_its_pointer_when_it_has_one() {
    // the pointer tells where a session's log is (a folder whose logs live elsewhere)
    let s = setup();
    let b_ = Births::default();
    let a = s.folder("A");
    let elsewhere = s.log_at(&s.folder("B"), "a1", &b_, NOW - 60.0, NOW - 5.0);
    s.pointer_at(&a, &elsewhere, NOW - 60.0);
    s.running("a1", &a, NOW - 60.0);
    assert_eq!(
        s.locator_at(Target::Any, NOW, &b_).poll().unwrap().path,
        elsewhere
    );
}

#[test]
fn after_its_pick_any_stays_while_claude_code_writes_live_files() {
    // moving to a new session is the window's choice (FLW-4, FLW-5)
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let la = s.log_at(&a, "a1", &b_, NOW - 900.0, NOW - 100.0);
    s.running("a1", &a, NOW - 900.0);
    let mut loc = s.locator_at(Target::Any, NOW, &b_);
    assert_eq!(loc.poll().unwrap().path, la);
    let lb = s.log_at(&b, "b1", &b_, NOW + 10.0, NOW + 20.0);
    s.pointer_at(&b, &lb, NOW + 10.0);
    s.running("b1", &b, NOW + 10.0);
    assert_eq!(loc.poll().unwrap().path, la, "a new running session");
    s.ended("a1", NOW + 30.0);
    assert_eq!(loc.poll().unwrap().path, la, "its own end");
}

#[test]
fn a_reused_pid_does_not_make_an_ended_session_run() {
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    s.log_at(&a, "old", &b_, NOW - 900.0, NOW - 1.0);
    s.running("old", &a, NOW - 900.0); // its pid is alive (reused)
    s.ended("old", NOW - 100.0); // but it ended after that process started
    let other = s.log_at(&b, "other", &b_, NOW - 900.0, NOW - 300.0);
    assert_eq!(
        s.locator_at(Target::Any, NOW, &b_).poll().unwrap().path,
        other
    );
}

#[test]
fn with_none_running_any_takes_an_ended_session_only_when_it_is_the_only_kind() {
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let ended = s.log_at(&a, "ended", &b_, NOW - 600.0, NOW - 5.0);
    s.pointer_at(&a, &ended, NOW - 600.0);
    s.ended("ended", NOW - 4.0);
    s.dead("ended", &a);
    let quiet = s.log_at(&b, "quiet", &b_, NOW - 3600.0, NOW - 3000.0);
    assert_eq!(
        s.locator_at(Target::Any, NOW, &b_).poll().unwrap().path,
        quiet
    );
    std::fs::remove_file(&quiet).unwrap();
    assert_eq!(
        s.locator_at(Target::Any, NOW, &b_).poll().unwrap().path,
        ended
    );
}

#[test]
fn without_live_files_a_late_pointer_does_not_take_any_over() {
    // FOL-1's rule after the pick, kept for a Claude Code without live files: a pointer
    // written after the pick takes over, but not one the hook wrote at a later turn
    let s = setup();
    let b_ = Births::default();
    let (a, b) = (s.folder("A"), s.folder("B"));
    let early = s.log_at(&a, "early", &b_, NOW - 3600.0, NOW - 600.0);
    let cur = s.log_at(&b, "cur", &b_, NOW - 120.0, NOW - 60.0);
    let mut loc = s.locator_at(Target::Any, NOW - 60.0, &b_);
    assert_eq!(loc.poll().unwrap().path, cur);
    set_mtime(&early, NOW);
    s.late_pointer(&a, &early, NOW);
    assert_eq!(loc.poll().unwrap().path, cur);
    s.pointer_at(&a, &early, NOW + 1.0); // a SessionStart (resume): it takes over
    assert_eq!(loc.poll().unwrap().path, early);
}
