//! History's reread of an old turn for one session never delays another session's frames
//! (review PRO-6, the part phase 3a left). The reread opens a log that blocks: the log is
//! swapped for a named pipe, whose open waits until the test opens its other end.

#![cfg(unix)]

mod common;

use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ccboard_core::follow::follower::HISTORY_MAX;
use ccboard_core::follow::locator::encode_project;
use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::{Hub, HubConfig};
use ccboard_core::shell::NoopShell;
use common::{TempDir, append, fixtures, wait_until};
use serde_json::{Value, json};

#[cfg(target_os = "macos")]
const O_NONBLOCK: i32 = 0x0004;
#[cfg(not(target_os = "macos"))]
const O_NONBLOCK: i32 = 0o4000;

/// Opens the pipe's writer end without waiting (so a reread waiting to open it goes on),
/// then closes it.
struct Release(PathBuf);

impl Drop for Release {
    fn drop(&mut self) {
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(O_NONBLOCK)
            .open(&self.0);
    }
}

fn log_dir(dirs: &Dirs, project: &Path) -> PathBuf {
    let logs = dirs.claude.join("projects").join(encode_project(project));
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::create_dir_all(project).unwrap();
    logs
}

#[test]
fn a_blocked_reread_of_an_old_turn_does_not_delay_another_sessions_frames() {
    let tmp = TempDir::new();
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    std::fs::create_dir_all(dirs.claude.join("sessions")).unwrap();
    std::fs::create_dir_all(&dirs.app).unwrap();
    let (a, b) = (tmp.join("a"), tmp.join("b"));
    // a: turn 1, then a turn 2 long enough that turn 1 leaves the follower's memory
    let cwd = a.to_string_lossy();
    let line = |v: Value| format!("{v}\n");
    let mut text = line(json!({"type": "user", "cwd": cwd, "message": {"content": "first"}}));
    text += &line(json!({"type": "user", "cwd": cwd, "message": {"content": "second"}}));
    for i in 0..=HISTORY_MAX {
        text += &line(
            json!({"type": "assistant", "message": {"stop_reason": "end_turn",
            "content": [{"type": "text", "text": format!("line {i}")}]}}),
        );
    }
    let log_a = log_dir(&dirs, &a).join("sa.jsonl");
    std::fs::write(&log_a, text).unwrap();
    let mixed = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let log_b = log_dir(&dirs, &b).join("sb.jsonl");
    std::fs::write(
        &log_b,
        mixed.replace("/Users/dev/demo", &b.to_string_lossy()),
    )
    .unwrap();
    let hub = Hub::new(HubConfig {
        dirs,
        project: a.clone(),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (ida, rxa) = hub.connect();
    let (idb, rxb) = hub.connect();
    // a reads its whole log, so the follower knows where turn 1 starts; b only what is new
    for (id, project, history) in [(ida, &a, "all"), (idb, &b, "tail")] {
        let sub =
            json!({"type": "subscribe", "sub": "main", "project": project, "history": history});
        hub.receive(id, &sub.to_string());
    }
    for _ in 0..3 {
        hub.tick();
    }
    // a's log becomes a pipe: reading it waits for a writer, and then for data
    std::fs::remove_file(&log_a).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&log_a).status();
    assert!(made.unwrap().success(), "mkfifo");
    // the writer end, opened when the test ends, pass or fail: the reread's open returns
    let _release = Release(log_a.clone());
    let asker = {
        let hub = hub.clone();
        let ask = json!({"type": "history", "sub": "main", "turn": 1}).to_string();
        std::thread::spawn(move || hub.receive(ida, &ask))
    };
    // the request is answered by a worker: it returns while the reread waits on the log
    // (before, it waited holding the hub, and every session's frames waited with it)
    wait_until(
        || asker.is_finished(),
        Duration::from_secs(10),
        "the history request to return while a's log blocks",
    );
    while rxb.try_recv().is_ok() {}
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
    stop.store(true, Ordering::Relaxed);
    let _ = ticker.join();
    let frame = got.expect("session b's new line while a's history reread waited");
    assert_eq!(frame["events"][0]["kind"], "ToolCall");
    // a writer opens the log: the reread's open returns, it reads nothing, and the next
    // tick sends its answer
    drop(_release);
    let mut answer = None;
    wait_until(
        || {
            hub.tick();
            answer = rxa
                .try_iter()
                .map(|t| serde_json::from_str::<Value>(&t).unwrap())
                .find(|f| f["type"] == "events" && f["history"] == true);
            answer.is_some()
        },
        Duration::from_secs(10),
        "a's history answer",
    );
    assert_eq!(answer.unwrap()["turn"], 1);
}
