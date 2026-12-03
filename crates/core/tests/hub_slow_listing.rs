//! A project listing for one session never delays another session's frames (review
//! PRO-6, the part phase 3a left). Its own test binary: it puts a fake `git` first on
//! PATH, which no other test may see.

#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ccboard_core::follow::locator::encode_project;
use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::{Hub, HubConfig};
use ccboard_core::shell::NoopShell;
use common::{TempDir, append, fixtures, wait_until};
use serde_json::{Value, json};

/// Opens the fake git's gate when the test ends, pass or fail, so no `git` is left waiting.
struct Gate(PathBuf);

impl Drop for Gate {
    fn drop(&mut self) {
        let _ = std::fs::write(self.0.join("open"), "");
    }
}

/// A `git` that says it started, then waits until the gate opens (or its folder is gone),
/// then fails.
fn fake_git(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let script = format!(
        "#!/bin/sh\n: > '{d}/started'\nwhile [ ! -e '{d}/open' ] && [ -d '{d}' ]; do sleep 0.02; done\nexit 1\n",
        d = dir.display()
    );
    let git = bin.join("git");
    std::fs::write(&git, script).unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // SAFETY: the only test in this binary, before any thread of its own starts
    unsafe { std::env::set_var("PATH", path) };
}

/// A session log in `project`, whose folder is the project.
fn session(dirs: &Dirs, project: &Path, id: &str) -> PathBuf {
    let logs = dirs.claude.join("projects").join(encode_project(project));
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::create_dir_all(project).unwrap();
    let text = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let log = logs.join(format!("{id}.jsonl"));
    std::fs::write(
        &log,
        text.replace("/Users/dev/demo", &project.to_string_lossy()),
    )
    .unwrap();
    log
}

#[test]
fn a_hung_project_listing_does_not_delay_another_sessions_frames() {
    let tmp = TempDir::new();
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    std::fs::create_dir_all(dirs.claude.join("sessions")).unwrap();
    std::fs::create_dir_all(&dirs.app).unwrap();
    let (a, b) = (tmp.join("a"), tmp.join("b"));
    session(&dirs, &a, "sa");
    let log_b = session(&dirs, &b, "sb");
    let hub = Hub::new(HubConfig {
        dirs,
        project: a.clone(),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (ida, rxa) = hub.connect();
    let (idb, rxb) = hub.connect();
    for (id, project) in [(ida, &a), (idb, &b)] {
        let sub =
            json!({"type": "subscribe", "sub": "main", "project": project, "history": "tail"});
        hub.receive(id, &sub.to_string());
    }
    // let the first ticks (and their git reads, with the real git) settle
    for _ in 0..3 {
        hub.tick();
    }
    fake_git(&tmp.0);
    let _gate = Gate(tmp.0.clone());
    // a's files pane asks for the project's files: `git ls-files` hangs
    let asker = {
        let hub = hub.clone();
        let ask = json!({"type": "project_files", "sub": "main"}).to_string();
        std::thread::spawn(move || hub.receive(ida, &ask))
    };
    wait_until(
        || tmp.join("started").exists(),
        Duration::from_secs(10),
        "git ls-files to start",
    );
    while rxb.try_recv().is_ok() {}
    // meanwhile session b gets a new line: its frames go out on the next ticks
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "b1", "name": "Bash", "input": {"command": "ls"}}]}});
    append(&log_b, format!("{call}\n").as_bytes());
    let stop = Arc::new(AtomicBool::new(false));
    let ticker = {
        let (hub, stop) = (hub.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                hub.tick();
            }
        })
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut got = None;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(text) = rxb.recv_timeout(left) else {
            break;
        };
        let frame: Value = serde_json::from_str(&text).unwrap();
        if frame["type"] == "events" {
            got = Some(frame);
            break;
        }
    }
    // open the gate before asserting, so a failure never leaves the threads waiting
    drop(_gate);
    let _ = asker.join();
    stop.store(true, Ordering::Relaxed);
    let _ = ticker.join();
    let frame = got.expect("session b's new line while a's project listing hung");
    assert_eq!(frame["events"][0]["kind"], "ToolCall");
    // git failed: a's listing still comes, from a walk of the folder
    let listing = rxa
        .try_iter()
        .map(|t| serde_json::from_str::<Value>(&t).unwrap())
        .find(|f| f["type"] == "project_files");
    assert!(listing.is_some(), "a's listing arrives once git gave up");
}
