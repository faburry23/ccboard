//! The `ccboard` command, run as a program on fixtures in temporary folders.

use std::path::{Path, PathBuf};
use std::time::Instant;

use assert_cmd::Command;
use serde_json::{Value, json};

/// A speed budget for the opt-in bench (`make bench`): the owner's Mac's figure, times
/// `CCBOARD_BENCH_SLACK` when set. CI sets 1.5: GitHub's shared macOS runners vary by a
/// third from run to run, and the budgets leave about 15 % (bench.yml).
fn budget(on_the_mac: f64) -> f64 {
    let slack = std::env::var("CCBOARD_BENCH_SLACK")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|s| *s >= 1.0)
        .unwrap_or(1.0);
    on_the_mac * slack
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

/// Claude Code's and ccboard's folders under a fresh temporary folder.
struct Env {
    root: PathBuf,
}

impl Env {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("ccboard-cli-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["claude/projects", "claude/sessions", "app/archive", "work"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let root = ccboard_core::paths::canonical(&root).unwrap();
        Self { root }
    }

    fn claude(&self) -> PathBuf {
        self.root.join("claude")
    }

    fn app(&self) -> PathBuf {
        self.root.join("app")
    }

    fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    fn cmd(&self) -> Command {
        let mut cmd = Command::cargo_bin("ccboard").unwrap();
        cmd.env("CLAUDE_CONFIG_DIR", self.claude())
            .env("CCBOARD_DIR", self.app())
            .env("HOME", &self.root)
            .env_remove("CCBOARD_DEBUG") // a developer's own setting must not change a test
            .current_dir(self.work());
        cmd
    }

    /// A fixture as a session log of the `work` folder.
    fn log(&self, fixture: &str, id: &str) -> PathBuf {
        let dir = self.claude().join("projects").join(encode(&self.work()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{id}.jsonl"));
        std::fs::copy(fixtures().join(fixture), &path).unwrap();
        path
    }

    fn archive(&self, fixture: &str, id: &str) {
        let to = self.app().join("archive").join(format!("{id}.jsonl"));
        std::fs::copy(fixtures().join(fixture), to).unwrap();
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn encode(path: &Path) -> String {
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

fn stdout(cmd: &mut Command) -> (String, i32) {
    let out = cmd.output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

// ---- status ---------------------------------------------------------------------------

#[test]
fn status_without_a_session() {
    let env = Env::new();
    assert_eq!(
        stdout(env.cmd().arg("status")),
        ("– no session\n".into(), 5)
    );
    let (out, code) = stdout(env.cmd().args(["status", "--json"]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((v["state"].clone(), code), (json!("no_session"), 5));
}

#[test]
fn debug_on_off_and_send_work_without_the_app() {
    // owner's note 20: an app that cannot open; the flag, and the logs gathered to send
    let env = Env::new();
    let (out, code) = stdout(env.cmd().args(["debug", "on"]));
    assert_eq!(code, 0, "{out}");
    assert!(env.app().join("debug-log.on").exists());
    // a run writes something to send
    stdout(env.cmd().arg("status"));
    std::fs::create_dir_all(env.root.join("Desktop")).unwrap();
    let (out, code) = stdout(env.cmd().args(["debug", "send"]));
    assert_eq!(code, 0, "{out}");
    let sent: Vec<String> = std::fs::read_dir(env.root.join("Desktop"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].starts_with("ccboard-debug-"), "{sent:?}");
    assert!(out.contains(&sent[0]), "{out}");
    let (_, code) = stdout(env.cmd().args(["debug", "off"]));
    assert_eq!(code, 0);
    assert!(!env.app().join("debug-log.on").exists());
}

#[test]
fn the_debug_log_is_written_only_when_asked() {
    // review.md B.1: PLAN 11's debug log, only with CCBOARD_DEBUG=1; a short command
    // writes `debug-logs/commands.log` (owner's note 20: the app and serve, one file a run)
    let env = Env::new();
    let log = env.app().join("debug-logs/commands.log");
    let (_, code) = stdout(env.cmd().arg("status"));
    assert_eq!(code, 5);
    assert!(!log.exists(), "nothing without the variable");
    let (_, code) = stdout(env.cmd().env("CCBOARD_DEBUG", "1").arg("status"));
    assert_eq!(code, 5);
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(text.contains("debug log started"), "{text}");
    // the header (owner's note 20): the build's commit and the machine; a clean end leaves
    // no run mark, so the next start reports no unfinished run
    assert!(
        text.contains("commit=") && text.contains("machine"),
        "{text}"
    );
    assert!(text.contains("cores=") && text.contains("arch="), "{text}");
    let runs = env.app().join(ccboard_core::diag::RUNS);
    assert_eq!(std::fs::read_dir(&runs).unwrap().count(), 0, "a clean end");
    // appended, never replaced
    stdout(env.cmd().env("CCBOARD_DEBUG", "1").arg("status"));
    let again = std::fs::read_to_string(&log).unwrap();
    assert_eq!(again.matches("debug log started").count(), 2);
    assert!(!again.contains("ended without quitting"), "{again}");
    // the hook stays silent and opens nothing
    let mut hook = env.cmd();
    hook.env("CCBOARD_DEBUG", "1")
        .arg("hook")
        .write_stdin(r#"{"hook_event_name": "Stop"}"#);
    let out = hook.output().unwrap();
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        again,
        "the hook writes no debug line"
    );
    // 9.13: the app's Help → Debug log leaves a flag file; the command honours it too
    std::fs::write(env.app().join("debug-log.on"), b"on\n").unwrap();
    let (_, code) = stdout(env.cmd().arg("status"));
    assert_eq!(code, 5);
    assert_eq!(
        std::fs::read_to_string(&log)
            .unwrap()
            .matches("debug log started")
            .count(),
        3,
        "the flag file turns the log on without the variable"
    );
    std::fs::remove_file(env.app().join("debug-log.on")).unwrap();
    stdout(env.cmd().arg("status"));
    assert_eq!(
        std::fs::read_to_string(&log)
            .unwrap()
            .matches("debug log started")
            .count(),
        3,
        "unticked: nothing more"
    );
}

#[test]
fn status_reads_the_live_file_and_the_end_of_the_log() {
    let env = Env::new();
    env.log("risky.jsonl", "s1");
    let live = json!({"pid": std::process::id(), "sessionId": "s1", "status": "busy", "statusUpdatedAt": 0});
    std::fs::write(env.claude().join("sessions/1.json"), live.to_string()).unwrap();
    let (out, code) = stdout(env.cmd().args(["status", "--short"]));
    assert_eq!(
        (out.trim(), code),
        ("◐ WORKING · $ git push --force origin main", 0)
    );
    let (out, _) = stdout(env.cmd().args(["status", "--json"]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["state"], "working");
    assert_eq!(v["doing"], "$ git push --force origin main");
    assert_eq!(v["code"], 0);
    let wait = json!({"pid": std::process::id(), "sessionId": "s1", "status": "waiting", "waitingFor": "permission prompt"});
    std::fs::write(env.claude().join("sessions/1.json"), wait.to_string()).unwrap();
    let approval = stdout(env.cmd().args(["status", "--short"]));
    assert_eq!(
        approval,
        ("⚠ NEEDS APPROVAL · permission prompt\n".into(), 2)
    );
}

#[test]
fn status_any_names_the_running_session_not_an_ended_hooked_one() {
    // follow plan FLW-3, note 13's case: this session started before the hook (no
    // pointer) and runs; another, hooked and later, ended and wrote last
    let env = Env::new();
    let mine = env.log("tasks.jsonl", "mine");
    set_mtime(&mine, 1_000_000.0);
    let live = json!({"pid": std::process::id(), "sessionId": "mine", "cwd": env.work(),
                      "status": "idle", "startedAt": 900_000_000});
    std::fs::write(env.claude().join("sessions/1.json"), live.to_string()).unwrap();
    let other = env.work().join("other");
    let dir = env.claude().join("projects").join(encode(&other));
    std::fs::create_dir_all(&dir).unwrap();
    let hooked = dir.join("hooked.jsonl");
    std::fs::copy(fixtures().join("tasks.jsonl"), &hooked).unwrap();
    set_mtime(&hooked, 1_000_100.0);
    let start = json!({"session_id": "hooked", "transcript_path": hooked, "cwd": other,
                       "hook_event_name": "SessionStart", "source": "startup"});
    hook(&env, &start);
    let end = json!({"session_id": "hooked", "transcript_path": hooked, "cwd": other,
                     "hook_event_name": "SessionEnd", "reason": "prompt_input_exit"});
    hook(&env, &end);
    let (out, _) = stdout(env.cmd().args(["status", "--any", "--json"]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["session"], "mine", "{out}");
    // named explicitly, the ended session is not running, whatever its log says
    let (out, code) = stdout(env.cmd().args(["status", "--session", "hooked", "--json"]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        (v["state"].clone(), v["inferred"].clone(), code),
        (json!("not_running"), json!(false), 4),
        "{out}"
    );
}

#[test]
fn status_is_inferred_without_a_live_file() {
    let env = Env::new();
    env.log("tasks.jsonl", "done");
    let (out, code) = stdout(env.cmd().args(["status", "--json"]));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        (v["state"].clone(), v["inferred"].clone(), code),
        (json!("your_turn"), json!(true), 1)
    );
}

// ---- hook -----------------------------------------------------------------------------

fn payload(env: &Env, id: &str, source: &str) -> String {
    let dir = env.claude().join("projects").join(encode(&env.work()));
    let transcript = dir.join(format!("{id}.jsonl"));
    let p = json!({"session_id": id, "transcript_path": transcript, "cwd": env.work(),
                   "hook_event_name": "SessionStart", "source": source});
    p.to_string()
}

#[cfg(unix)]
#[test]
fn status_says_an_error_with_a_code_of_its_own() {
    // review SYS-19: every error exited 1, which `status` documents as YOUR TURN: a
    // status bar said "your turn" when the folder it ran in was gone
    let env = Env::new();
    let bin = assert_cmd::cargo::cargo_bin("ccboard");
    let gone = env.work().join("gone");
    std::fs::create_dir_all(&gone).unwrap();
    let script = format!(
        "cd '{}' && rmdir '{}' && exec '{}' status",
        gone.display(),
        gone.display(),
        bin.display()
    );
    let out = std::process::Command::new("sh")
        .args(["-c", &script])
        .env("CLAUDE_CONFIG_DIR", env.claude())
        .env("CCBOARD_DIR", env.app())
        .env("HOME", &env.root)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(6),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(unix)]
#[test]
fn serve_stops_cleanly_on_sigterm() {
    // review SYS-21: SIGTERM (`ccboard ps --kill`) ended `ccboard serve` without running
    // any destructor: a `tailscale serve` child stayed, routing the tailnet to a dead
    // port, and server.json stayed. Tailscale cannot run here; server.json, removed only
    // by a clean stop, shows whether the stop was clean.
    let env = Env::new();
    let bin = assert_cmd::cargo::cargo_bin("ccboard");
    let mut serve = std::process::Command::new(bin)
        .arg("serve")
        .env("CLAUDE_CONFIG_DIR", env.claude())
        .env("CCBOARD_DIR", env.app())
        .env("HOME", &env.root)
        .current_dir(env.work())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let info = env.app().join("server.json");
    let deadline = Instant::now() + std::time::Duration::from_secs(20);
    while !info.exists() && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20)); // the poll interval
    }
    assert!(info.exists(), "the server never wrote server.json");
    let sent = std::process::Command::new("kill")
        .args(["-TERM", &serve.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    let deadline = Instant::now() + std::time::Duration::from_secs(20);
    let status = loop {
        if let Some(status) = serve.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() > deadline {
            let _ = serve.kill();
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20)); // the poll interval
    };
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(0),
        "serve ended by the signal"
    );
    assert!(!info.exists(), "server.json is left behind");
}

#[cfg(unix)]
#[test]
fn panes_dev_stops_cleanly_on_sigterm() {
    // review SYS-32: `ccboard panes dev` looped forever with no signal handling, so Ctrl+C
    // or SIGTERM ended it without dropping its server, and server.json stayed
    let env = Env::new();
    let bin = assert_cmd::cargo::cargo_bin("ccboard");
    let clock = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/panes/clock");
    let mut dev = std::process::Command::new(bin)
        .args(["panes", "dev", "--no-open"])
        .arg(&clock)
        .env("CLAUDE_CONFIG_DIR", env.claude())
        .env("CCBOARD_DIR", env.app())
        .env("HOME", &env.root)
        .current_dir(env.work())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let info = env.app().join("server.json");
    let deadline = Instant::now() + std::time::Duration::from_secs(20);
    while !info.exists() && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20)); // the poll interval
    }
    assert!(info.exists(), "panes dev never wrote server.json");
    let sent = std::process::Command::new("kill")
        .args(["-TERM", &dev.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    let deadline = Instant::now() + std::time::Duration::from_secs(20);
    let status = loop {
        if let Some(status) = dev.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() > deadline {
            let _ = dev.kill();
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20)); // the poll interval
    };
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(0),
        "panes dev ended by the signal"
    );
    assert!(!info.exists(), "server.json is left behind");
}

#[test]
fn measure_refuses_durations_it_cannot_use() {
    // review SYS-13: a negative or NaN duration panicked in Duration::from_secs_f64, and
    // --interval 0 refreshed in a tight loop at full CPU
    let env = Env::new();
    let me = std::process::id().to_string();
    for args in [
        ["--seconds", "-1", "--interval", "0.1"],
        ["--seconds", "NaN", "--interval", "0.1"],
        ["--seconds", "0.3", "--interval", "0"],
    ] {
        let out = env
            .cmd()
            .arg("measure")
            .arg(&me)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn the_hook_writes_no_pointer_outside_its_folder() {
    // review SYS-16: the pointer file was named by the session id as given; "../x"
    // wrote outside <app dir>/sessions
    let env = Env::new();
    for id in ["../escaped", "a/b", "..\\c"] {
        let out = env
            .cmd()
            .arg("hook")
            .write_stdin(payload(&env, id, "startup"))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
    }
    assert!(
        !env.app().join("escaped.json").exists(),
        "written outside sessions/"
    );
    assert!(!env.app().join("sessions/a").exists());
    let names: Vec<String> = std::fs::read_dir(env.app().join("sessions"))
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(names.is_empty(), "no pointer for a bad id: {names:?}");
}

#[test]
fn the_hook_is_silent_and_always_exits_zero() {
    let env = Env::new();
    let inputs = [
        payload(&env, "s1", "startup"),
        "not json".into(),
        String::new(),
        "[1,2]".into(),
        "{\"cwd\": 5}".into(),
    ];
    for input in inputs {
        let out = env.cmd().arg("hook").write_stdin(input).output().unwrap();
        assert_eq!(
            (out.status.code(), out.stdout.len(), out.stderr.len()),
            (Some(0), 0, 0)
        );
    }
    let bytes = std::fs::read(env.app().join("sessions/s1.json")).unwrap();
    let pointer: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        (pointer["session_id"].clone(), pointer["source"].clone()),
        (json!("s1"), json!("startup"))
    );
}

/// PLAN 7.8: the hook answers fast (Claude Code waits for it). A wall-clock budget, so
/// it runs in `make bench` only (--release, `--ignored`), never in `make test`: a loaded
/// debug machine fails it for reasons that are not the hook's.
#[test]
#[ignore]
fn the_hook_answers_in_under_500_ms() {
    let env = Env::new();
    // the first program a test starts costs most of a second on macOS whatever it is:
    // start one first, so the hook is what gets timed
    let _ = env.cmd().arg("--version").output();
    let late = event(&env, "s2", "Stop").to_string();
    let end = event(&env, "s2", "SessionEnd").to_string();
    for input in [payload(&env, "s1", "startup"), late, end, "not json".into()] {
        let start = Instant::now();
        let out = env.cmd().arg("hook").write_stdin(input).output().unwrap();
        let took = start.elapsed();
        assert_eq!(out.status.code(), Some(0));
        println!("hook: {took:?}");
        assert!(took.as_secs_f64() < budget(0.5), "the hook took {took:?}");
    }
}

#[test]
fn notification_and_stop_touch_the_wake_file() {
    let env = Env::new();
    let stop = json!({"hook_event_name": "Stop"}).to_string();
    let out = env.cmd().arg("hook").write_stdin(stop).output().unwrap();
    assert!(out.status.success() && out.stdout.is_empty());
    assert!(env.app().join("wake").exists());
    assert!(
        !env.app().join("sessions").exists(),
        "no pointer for a Stop"
    );
}

/// A payload for `event` naming session `id` of the `work` folder.
fn event(env: &Env, id: &str, event: &str) -> Value {
    let mut p: Value = serde_json::from_str(&payload(env, id, "startup")).unwrap();
    p["hook_event_name"] = json!(event);
    p.as_object_mut().unwrap().shift_remove("source");
    p
}

fn set_mtime(path: &Path, secs: f64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(secs);
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

fn hook(env: &Env, input: &Value) {
    let out = env
        .cmd()
        .arg("hook")
        .write_stdin(input.to_string())
        .output()
        .unwrap();
    assert_eq!(
        (out.status.code(), out.stdout.len(), out.stderr.len()),
        (Some(0), 0, 0),
        "the hook exits 0 and prints nothing"
    );
}

#[test]
fn a_stop_writes_a_late_pointer_once_and_never_rewrites_it() {
    // follow plan FLW-1: a session started before the hook gets a pointer at its next
    // turn; the pointer's mtime is read as the session's start, so it is never rewritten
    let env = Env::new();
    let pointer = env.app().join("sessions/early.json");
    hook(&env, &event(&env, "early", "Stop"));
    let v: Value = serde_json::from_slice(&std::fs::read(&pointer).unwrap()).unwrap();
    assert_eq!(
        (v["session_id"].clone(), v["late"].clone()),
        (json!("early"), json!(true))
    );
    assert_eq!(v["cwd"], json!(env.work()));
    assert!(env.app().join("wake").exists());
    set_mtime(&pointer, 1_000.0);
    hook(&env, &event(&env, "early", "Stop"));
    hook(&env, &event(&env, "early", "Notification"));
    assert_eq!(
        ccboard_core::paths::mtime(&pointer),
        1_000.0,
        "the pointer was rewritten"
    );
    // a pointer the SessionStart wrote is not rewritten either, nor marked late
    hook(
        &env,
        &serde_json::from_str(&payload(&env, "hooked", "startup")).unwrap(),
    );
    let started = env.app().join("sessions/hooked.json");
    set_mtime(&started, 2_000.0);
    hook(&env, &event(&env, "hooked", "Stop"));
    assert_eq!(ccboard_core::paths::mtime(&started), 2_000.0);
    let v: Value = serde_json::from_slice(&std::fs::read(&started).unwrap()).unwrap();
    assert_eq!(v["late"], Value::Null);
    // a subagent's Stop writes nothing
    let mut sub = event(&env, "sub", "Stop");
    sub["agent_id"] = json!("a1");
    hook(&env, &sub);
    assert!(!env.app().join("sessions/sub.json").exists());
}

#[test]
fn session_end_writes_its_mark_and_leaves_the_pointer() {
    // follow plan FLW-1: `/exit` (Claude Code's SessionEnd) finishes the session
    let env = Env::new();
    hook(
        &env,
        &serde_json::from_str(&payload(&env, "s1", "startup")).unwrap(),
    );
    let pointer = env.app().join("sessions/s1.json");
    let before = std::fs::read(&pointer).unwrap();
    set_mtime(&pointer, 1_000.0);
    let mut end = event(&env, "s1", "SessionEnd");
    end["reason"] = json!("prompt_input_exit");
    hook(&env, &end);
    let mark = env.app().join("sessions/s1.ended");
    let text = std::fs::read_to_string(&mark).unwrap();
    let written: Value = serde_json::from_str(&text).unwrap();
    assert!(written["time"].as_f64().is_some(), "the time: {text:?}");
    // the processes above the hook: this test ran it, so it is one of them (owner's note
    // 29: the Claude Code process that ran the hook is one of them in a real run)
    let pids: Vec<u64> = written["pids"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    assert!(pids.contains(&u64::from(std::process::id())), "{text}");
    assert!(env.app().join("wake").exists());
    assert_eq!(std::fs::read(&pointer).unwrap(), before);
    assert_eq!(ccboard_core::paths::mtime(&pointer), 1_000.0);
    // without a pointer, SessionEnd writes none
    hook(&env, &event(&env, "nopointer", "SessionEnd"));
    assert!(env.app().join("sessions/nopointer.ended").exists());
    assert!(!env.app().join("sessions/nopointer.json").exists());
    // a subagent's SessionEnd writes nothing
    let mut sub = event(&env, "sub", "SessionEnd");
    sub["agent_id"] = json!("a1");
    hook(&env, &sub);
    assert!(!env.app().join("sessions/sub.ended").exists());
    // nor does one with a bad id
    hook(&env, &event(&env, "../x", "SessionEnd"));
    assert!(!env.app().join("x.ended").exists());
    // a resume starts the session again: the mark goes
    hook(
        &env,
        &serde_json::from_str(&payload(&env, "s1", "resume")).unwrap(),
    );
    assert!(!mark.exists(), "the mark stays after a resume");
}

#[test]
fn a_subagent_start_writes_no_pointer() {
    let env = Env::new();
    let mut p: Value = serde_json::from_str(&payload(&env, "sub", "startup")).unwrap();
    p["agent_id"] = json!("a1");
    env.cmd()
        .arg("hook")
        .write_stdin(p.to_string())
        .assert()
        .success();
    assert!(!env.app().join("sessions/sub.json").exists());
}

#[test]
fn carry_over_prints_the_previous_sessions_open_todos_only_when_asked() {
    let env = Env::new();
    env.log("mixed.jsonl", "previous");
    let (out, code) = stdout(
        env.cmd()
            .arg("hook")
            .write_stdin(payload(&env, "next", "clear")),
    );
    assert_eq!(
        (out.as_str(), code),
        ("", 0),
        "without --carry-over nothing reaches Claude"
    );
    let (out, _) = stdout(
        env.cmd()
            .args(["hook", "--carry-over"])
            .write_stdin(payload(&env, "next", "clear")),
    );
    let head =
        "Open to-dos carried over by ccboard from the previous session in this folder (previous";
    assert!(out.starts_with(head), "{out}");
    assert!(out.contains("- [in_progress] Ship it"));
    let (out, _) = stdout(
        env.cmd()
            .args(["hook", "--carry-over"])
            .write_stdin(payload(&env, "next", "resume")),
    );
    assert_eq!(out, "", "only on a fresh start or /clear");
}

#[cfg(unix)]
#[test]
fn without_carry_over_the_hook_copies_the_notes_and_reads_no_log() {
    // review SYS-17: the hook read the whole previous log on every start or /clear, even
    // without --carry-over (only the notes are copied then). The previous log here is a
    // named pipe: reading it waits for ever, so a hook that reads it is stopped by the
    // timeout.
    let env = Env::new();
    let dir = env.claude().join("projects").join(encode(&env.work()));
    std::fs::create_dir_all(&dir).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(dir.join("previous.jsonl"))
        .status();
    assert!(made.unwrap().success());
    {
        let conn = ccboard_core::store::db::open(&env.app().join("ccboard.sqlite")).unwrap();
        ccboard_core::store::notes::notes_set(&conn, "previous", "keep these").unwrap();
    }
    let out = env
        .cmd()
        .arg("hook")
        .timeout(std::time::Duration::from_secs(10))
        .write_stdin(payload(&env, "next", "clear"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "the hook read the previous log");
    let conn = ccboard_core::store::db::open(&env.app().join("ccboard.sqlite")).unwrap();
    let notes = ccboard_core::store::notes::notes_get(&conn, "next").unwrap();
    assert!(notes.contains("keep these"), "{notes:?}");
}

#[test]
fn carry_over_of_a_20_mb_log_is_fast() {
    // review.md B.8: only the lines that can make a to-do list are parsed. Under 50 ms
    // in --release (process start included); a debug build only has to finish.
    let env = Env::new();
    let path = env.log("mixed.jsonl", "previous");
    let fixture = std::fs::read(&path).unwrap();
    let pad = json!({"type": "user", "timestamp": "2026-11-24T09:00:00.000Z",
        "message": {"content": [{"type": "tool_result", "tool_use_id": "other", "content": "x".repeat(10_000)}]}});
    let pad = format!("{pad}\n");
    let mut data = pad.repeat(20_000_000 / pad.len());
    data.push_str(std::str::from_utf8(&fixture).unwrap());
    std::fs::write(&path, data).unwrap();
    // the first read of a 20 MB file the test has just written costs macOS about 300 ms
    // whatever reads it; Claude's log was written long before the hook runs
    let warm = env
        .cmd()
        .args(["hook", "--carry-over"])
        .write_stdin(payload(&env, "next", "clear"))
        .output()
        .unwrap();
    assert!(warm.status.success());
    let start = Instant::now();
    let (out, code) = stdout(
        env.cmd()
            .args(["hook", "--carry-over"])
            .write_stdin(payload(&env, "next", "clear")),
    );
    let took = start.elapsed();
    assert_eq!(code, 0);
    assert!(out.contains("- [in_progress] Ship it"), "{out}");
    let limit = if cfg!(debug_assertions) { 5_000 } else { 50 };
    assert!(took.as_millis() < limit, "the hook took {took:?}");
}

// ---- init -----------------------------------------------------------------------------

#[test]
fn init_asks_then_adds_the_hooks_once() {
    let env = Env::new();
    let settings = env.claude().join("settings.json");
    let mine = json!({"model": "opus", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "other"}]}]}});
    std::fs::write(&settings, mine.to_string()).unwrap();
    let (out, _) = stdout(env.cmd().arg("init").write_stdin("n\n"));
    assert!(out.contains("Nothing changed."));
    let (out, code) = stdout(env.cmd().arg("init").write_stdin("y\n"));
    assert!(out.contains("Added to") && code == 0, "{out}");
    let v: Value = serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    assert_eq!(v["model"], "opus", "other settings stay");
    assert_eq!(
        v["hooks"]["Stop"].as_array().unwrap().len(),
        2,
        "the user's own hook stays"
    );
    for event in ccboard_core::hook_setup::EVENTS {
        assert!(v["hooks"][event].to_string().contains(" hook"), "{event}");
    }
    let (out, _) = stdout(env.cmd().arg("init").write_stdin("y\n"));
    assert!(out.contains("already registered"));
}

#[test]
fn init_offers_session_end_to_an_install_without_it() {
    // follow plan FLW-1: an install from before SessionEnd was registered
    let env = Env::new();
    let settings = env.claude().join("settings.json");
    std::fs::write(&settings, "{}").unwrap();
    let (out, code) = stdout(env.cmd().arg("init").write_stdin("y\n"));
    assert_eq!(code, 0, "{out}");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    v["hooks"]
        .as_object_mut()
        .unwrap()
        .shift_remove("SessionEnd");
    std::fs::write(&settings, v.to_string()).unwrap();
    let (out, _) = stdout(env.cmd().arg("init").write_stdin("n\n"));
    assert!(
        out.contains("The hook is registered, but without SessionEnd: add it? [y/N]"),
        "{out}"
    );
    let (out, code) = stdout(env.cmd().arg("init").write_stdin("y\n"));
    assert!(out.contains("updated") && code == 0, "{out}");
    let v: Value = serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    let hook = ccboard_core::hook_setup::registered(&v).unwrap();
    assert!(hook.missing.is_empty(), "{:?}", hook.missing);
}

#[test]
fn init_updates_a_stale_path_and_adds_carry_over() {
    // review SYS-10: merge skipped every event that had one of ours, so a hook left by a
    // moved binary, or a plain init followed by `--carry-over`, stayed as it was
    let env = Env::new();
    let settings = env.claude().join("settings.json");
    let old = ccboard_core::hook_setup::snippet("/old/place/ccboard hook", false);
    let mut mine = json!({"model": "opus"});
    mine["hooks"] = old["hooks"].clone();
    std::fs::write(&settings, mine.to_string()).unwrap();
    let read = || -> Value { serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap() };
    let (out, code) = stdout(env.cmd().arg("init").write_stdin("y\n"));
    assert_eq!(code, 0, "{out}");
    let hook = ccboard_core::hook_setup::registered(&read()).unwrap();
    assert!(
        !hook.command.starts_with("/old/place"),
        "still the old path: {out}"
    );
    assert!(out.contains("updated"), "{out}");
    assert_eq!(read()["model"], "opus");
    let (out, _) = stdout(env.cmd().args(["init", "--carry-over"]).write_stdin("y\n"));
    let hook = ccboard_core::hook_setup::registered(&read()).unwrap();
    assert!(hook.carry_over, "carry-over added: {out}");
    let (out, _) = stdout(env.cmd().args(["init", "--carry-over"]).write_stdin("y\n"));
    assert!(out.contains("already registered"), "{out}");
}

#[cfg(unix)]
#[test]
fn init_changes_nothing_when_the_settings_cannot_be_read() {
    // review SYS-4 = FOL-5: every read error was taken for "no file", and the user's
    // settings were replaced by the hook alone
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new();
    let settings = env.claude().join("settings.json");
    let mine = json!({"model": "opus", "env": {"X": "1"}}).to_string();
    std::fs::write(&settings, &mine).unwrap();
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o000)).unwrap();
    let (out, code) = stdout(env.cmd().arg("init").write_stdin("y\n"));
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap(),
        mine,
        "the user's settings are as they were: {out}"
    );
    assert_ne!(code, 0, "{out}");
}

// ---- the store ------------------------------------------------------------------------

const MIXED: &str = "11111111-2222-4333-8444-555555555555";

#[test]
fn sessions_grep_stats_history_reindex() {
    let env = Env::new();
    env.archive("mixed.jsonl", MIXED);
    env.archive("tasks.jsonl", "ce36fae0-cb8e-4c38-8587-9a4e4098ea4e");
    let (out, code) = stdout(env.cmd().arg("sessions"));
    assert!(
        out.contains("11111111")
            && out.contains("Fix greeting")
            && out.contains("2 sessions")
            && code == 0,
        "{out}"
    );
    let (out, code) = stdout(env.cmd().args(["grep", "pytest"]));
    assert!(
        out.contains("11111111") && out.contains("python -m pytest -q") && code == 0,
        "{out}"
    );
    assert_eq!(stdout(env.cmd().args(["grep", "nothing-like-this"])).1, 1);
    let (out, _) = stdout(
        env.cmd()
            .args(["stats", "--all", "--days", "100000", "--format", "json"]),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&out)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        stdout(env.cmd().args(["stats", "--project", "/nowhere"])).1,
        1
    );
    let (out, code) = stdout(env.cmd().args(["history", "/Users/dev/demo/hello.py"]));
    assert!(
        out.contains("turn 1") && out.contains("Fix the greeting") && code == 0,
        "{out}"
    );
    let (out, _) = stdout(env.cmd().arg("reindex"));
    assert_eq!(out.trim(), "indexed 2 archived sessions");
}

#[test]
fn export_to_stdout_and_to_a_redacted_file() {
    let env = Env::new();
    env.archive("mixed.jsonl", MIXED);
    let (out, code) = stdout(env.cmd().args(["export", "11111111", "-o", "-"]));
    assert!(out.contains("Fix the greeting") && code == 0);
    let (out, _) = stdout(
        env.cmd()
            .args(["export", "11111111", "--format", "review", "-o", "-"]),
    );
    assert!(out.starts_with("# Review: Fix greeting"));
    let args = [
        "export", "11111111", "--format", "html", "--redact", "-o", "out.html",
    ];
    let (out, code) = stdout(env.cmd().args(args));
    assert!(out.contains("wrote out.html") && code == 0, "{out}");
    assert!(env.work().join("out.html.redact.txt").exists());
    assert_eq!(stdout(env.cmd().args(["export", "nope", "-o", "-"])).1, 1);
}

#[test]
fn export_finds_the_folders_session() {
    let env = Env::new();
    env.log("mixed.jsonl", "abcdef12-0000");
    let (out, code) = stdout(env.cmd().args(["export", "-o", "-"]));
    assert!(out.contains("Fix the greeting") && code == 0);
}

#[test]
fn approvals_with_nothing_recorded() {
    let env = Env::new();
    let (out, code) = stdout(env.cmd().arg("approvals"));
    assert!(out.contains("Commands you approved by hand") && code == 1);
}

#[test]
fn clean_removes_stale_locks_and_old_sessions_only_when_asked() {
    let env = Env::new();
    env.archive("tasks.jsonl", "old");
    let lock = env.app().join("archive/old.lock");
    std::fs::write(&lock, b"").unwrap();
    let (out, _) = stdout(env.cmd().args(["clean", "--dry-run"]));
    assert!(out.contains("would remove 1 stale lock file(s)"));
    assert!(lock.exists());
    let (out, _) = stdout(env.cmd().arg("clean"));
    assert!(out.contains("removed 1 stale lock file(s)") && !lock.exists());
    let (out, _) = stdout(env.cmd().args(["clean", "--archive-days", "30"]));
    assert!(
        out.contains("removed 0 archived sessions"),
        "recent ones stay: {out}"
    );
}

// ---- the rest -------------------------------------------------------------------------

#[test]
fn audit_lists_the_real_paths() {
    let env = Env::new();
    let (out, code) = stdout(env.cmd().arg("audit"));
    // paths compared with `/`, whatever the system writes (Windows: `\`)
    let slash = |s: String| s.replace('\\', "/");
    let out = slash(out);
    assert!(
        code == 0
            && out.contains(&slash(
                env.app().join("ccboard.sqlite").display().to_string()
            ))
    );
    assert!(
        out.contains(&slash(format!("{}/settings.json", env.claude().display())))
            && out.contains("127.0.0.1")
    );
    // review SYS-24 = DOC-4: the rows audit left out, and the app's hook menu
    let app = slash(env.app().display().to_string());
    for path in ["server.json", "panes/<id>/", "rules.toml", "debug-log.on"] {
        assert!(out.contains(&format!("{app}/{path}")), "{path}: {out}");
    }
    assert!(out.contains("Help → Install hook"), "{out}");
    assert!(
        out.contains("tailscale serve") && out.contains("webhook"),
        "{out}"
    );
    // review SYS-35: what the local server serves without a token, as SECURITY.md says
    assert!(
        out.contains("/api/health (the version)")
            && out.contains("/panes/<id>/… (your installed panes")
            && out.contains("Access-Control-Allow-Origin: *"),
        "{out}"
    );
    assert_eq!(
        out.lines()
            .filter(|l| !l.starts_with(' ') && !l.is_empty())
            .count()
            - 2,
        ccboard_core::footprint::ROWS.len(),
        "a line per row, then the two closing lines"
    );
}

#[test]
fn ps_runs() {
    let env = Env::new();
    let (out, code) = stdout(env.cmd().arg("ps"));
    let listed = code == 0 && out.starts_with("PID");
    assert!(
        code == 1 && out.contains("no ccboard processes") || listed,
        "{out}"
    );
}

#[cfg(unix)]
#[test]
fn ps_kill_stops_only_ccboard_processes() {
    // review SYS-7: an explicit pid was signalled whatever it was, then hard-killed; a
    // typo or Claude Code's own pid would be stopped
    let env = Env::new();
    let mut other = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let pid = other.id().to_string();
    let (out, _) = stdout(env.cmd().args(["ps", "--kill", &pid]));
    let alive = other.try_wait().unwrap().is_none();
    let _ = other.kill();
    let _ = other.wait();
    assert!(alive, "a process that is not ccboard was stopped: {out}");
    assert!(out.contains("not a ccboard process"), "{out}");
}

#[test]
fn import_ccview_copies_the_archive_notes_marks_layouts_and_keys() {
    let env = Env::new();
    let old = env.claude().join("ccview");
    std::fs::create_dir_all(old.join("archive")).unwrap();
    std::fs::create_dir_all(old.join("layouts")).unwrap();
    std::fs::copy(
        fixtures().join("mixed.jsonl"),
        old.join(format!("archive/{MIXED}.jsonl")),
    )
    .unwrap();
    std::fs::write(old.join(format!("archive/{MIXED}.notes.md")), "zebra notes").unwrap();
    let marks = json!([{"turn": 2, "line": null, "label": "look", "time": 1}]);
    std::fs::write(
        old.join(format!("archive/{MIXED}.marks.json")),
        marks.to_string(),
    )
    .unwrap();
    std::fs::write(
        old.join("layouts/mine.json"),
        json!({"view": "commands"}).to_string(),
    )
    .unwrap();
    std::fs::write(old.join("layouts/1795000000-123.json"), "{}").unwrap();
    std::fs::write(old.join("keys.json"), json!({"zoom": "Z"}).to_string()).unwrap();
    let (out, _) = stdout(env.cmd().arg("import-ccview").write_stdin("n\n"));
    assert!(out.contains("Nothing changed."));
    let (out, code) = stdout(env.cmd().args(["import-ccview", "--yes"]));
    assert!(
        out.contains("Imported 1 sessions (1 indexed)") && code == 0,
        "{out}"
    );
    assert!(env.app().join(format!("archive/{MIXED}.jsonl")).exists());
    let (out, _) = stdout(env.cmd().args(["grep", "zebra"]));
    assert!(out.contains("notes"), "{out}");
    assert!(
        old.join(format!("archive/{MIXED}.jsonl")).exists(),
        "the originals stay"
    );
}

#[test]
fn measure_samples_a_process() {
    let env = Env::new();
    let me = std::process::id().to_string();
    let (out, code) =
        stdout(
            env.cmd()
                .args(["measure", &me, "--seconds", "0.3", "--interval", "0.1"]),
        );
    assert!(code == 0 && out.contains("avg CPU%"), "{out}");
    assert!(
        out.contains("growth"),
        "first, last and growth for the eight-hour run"
    );
    // --log appends a CSV line per sample (PLAN 4.5)
    let log = env.work().join("m.csv");
    let (_, code) = stdout(env.cmd().args([
        "measure",
        &me,
        "--seconds",
        "0.3",
        "--interval",
        "0.1",
        "--log",
        log.to_str().unwrap(),
    ]));
    assert_eq!(code, 0);
    let csv = std::fs::read_to_string(&log).unwrap();
    assert!(
        csv.starts_with("seconds,pid,program,cpu_percent,rss_bytes\n"),
        "{csv}"
    );
    assert!(csv.lines().count() >= 3, "{csv}");
}

#[test]
fn query_is_read_only_and_answers_the_letter_count() {
    let env = Env::new();
    env.archive("mixed.jsonl", MIXED);
    env.cmd().arg("sessions").assert().success(); // builds the database
    let sql = "SELECT turn, LENGTH(text) - LENGTH(REPLACE(text,'a','')) AS a_count FROM answers WHERE session_id = ? ORDER BY turn";
    let (out, code) = stdout(env.cmd().args(["query", sql, "--params", MIXED]));
    assert_eq!(code, 0);
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        ["turn  a_count", "1     1", "(1 row)"]
    );
    let (out, _) = stdout(
        env.cmd()
            .args(["query", "SELECT id, turns FROM sessions", "--json"]),
    );
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["turns"], 3);
    let refused = env
        .cmd()
        .args(["query", "DELETE FROM sessions"])
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("only read-only statements"));
}

#[test]
fn the_boards_frame_fixtures_are_current() {
    // mixed: most event kinds; risky: a danger finding; claims: test runs and claims;
    // web: fetches, a search, a background command and a monitor; agents: two subagents
    for name in ["mixed", "risky", "claims", "web", "agents"] {
        let env = Env::new();
        let (out, code) = stdout(env.cmd().args([
            "dump-frames",
            fixtures().join(format!("{name}.jsonl")).to_str().unwrap(),
        ]));
        assert_eq!(code, 0);
        let frames: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(frames[0]["type"], "welcome");
        assert_eq!(frames[1]["type"], "session");
        let path = fixtures().join(format!("frames/{name}.json"));
        if std::env::var_os("CCBOARD_UPDATE_EXPECTED").is_some() {
            std::fs::write(&path, &out).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            out, want,
            "tests/fixtures/frames/{name}.json is stale: CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard --test cli"
        );
    }
}

// ---- config (phase 9.5b) ----------------------------------------------------------------

#[test]
fn config_export_then_import_into_a_fresh_data_folder() {
    use ccboard_core::store::{db, db_path, layouts, settings};
    let from = Env::new();
    {
        let conn = db::open(&db_path(&from.app())).unwrap();
        let values = [
            ("theme".to_string(), json!("dark")),
            ("notify.idle_minutes".to_string(), json!(10)),
            (
                ccboard_core::follow::ON_NEW_SESSION.to_string(),
                json!("stay"),
            ),
            (
                ccboard_core::follow::ON_SESSION_END.to_string(),
                json!("switch"),
            ),
            ("pane:letter-count".to_string(), json!({"x": 1})),
            ("games.snake.best".to_string(), json!(42)),
        ]
        .into();
        settings::put(&conn, &values).unwrap();
        layouts::put(&conn, "work", &json!({"view": "commands"})).unwrap();
        layouts::put(&conn, "last", &json!({"view": "diffs"})).unwrap();
    }
    let file = from.work().join("ccboard-settings.json");
    let (out, code) = stdout(
        from.cmd()
            .args(["config", "export", file.to_str().unwrap()]),
    );
    assert_eq!(code, 0, "{out}");
    let written: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(written["ccboard"], 1);
    assert_eq!(written["settings"]["theme"], "dark");
    // the two following settings travel (FLW-5a)
    assert_eq!(written["settings"]["follow.on_new_session"], "stay");
    assert_eq!(written["settings"]["follow.on_session_end"], "switch");
    assert!(
        written["settings"].get("pane:letter-count").is_none(),
        "a pane's own"
    );
    assert!(
        written["settings"].get("games.snake.best").is_none(),
        "a high score"
    );
    assert_eq!(written["layouts"]["work"], json!({"view": "commands"}));

    let to = Env::new();
    let (out, code) = stdout(
        to.cmd()
            .args(["config", "import", file.to_str().unwrap()])
            .write_stdin("n\n"),
    );
    assert_eq!(code, 1);
    assert!(
        out.contains("setting theme: (unset) -> \"dark\"") && out.contains("layout work: added"),
        "{out}"
    );
    assert!(out.contains("Nothing changed."));
    let (out, code) = stdout(
        to.cmd()
            .args(["config", "import", file.to_str().unwrap(), "--yes"]),
    );
    assert_eq!(code, 0, "{out}");
    let conn = db::open(&db_path(&to.app())).unwrap();
    let got = settings::get_all(&conn).unwrap();
    assert_eq!(got["theme"], "dark");
    assert_eq!(got["notify.idle_minutes"], 10);
    assert_eq!(got["follow.on_session_end"], "switch");
    assert!(!got.contains_key("games.snake.best"));
    assert_eq!(
        layouts::get(&conn, "last").unwrap(),
        Some(json!({"view": "diffs"}))
    );
    let (out, _) = stdout(to.cmd().args(["config", "import", file.to_str().unwrap()]));
    assert!(out.contains("Nothing to change"), "{out}");
}
