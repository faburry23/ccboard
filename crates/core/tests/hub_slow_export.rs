//! An export that takes long never delays another session's frames (review PRO-21: the
//! `search` and `export` frames ran under the hub's lock). The archived log is a named
//! pipe, so the export's read waits until the test closes the pipe's other end.

#![cfg(unix)]

mod common;

use std::fs::File;
use std::os::unix::fs::OpenOptionsExt;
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

#[cfg(target_os = "macos")]
const O_NONBLOCK: i32 = 0x0004;
#[cfg(not(target_os = "macos"))]
const O_NONBLOCK: i32 = 0o4000;

/// The pipe's writer end, opened without waiting. It opens only once a reader waits on
/// the pipe (ENXIO before), so it also says the export has reached its read; held open,
/// the read waits for data; dropped, the read sees the end.
fn writer_once_read(pipe: &Path) -> File {
    let mut writer = None;
    wait_until(
        || {
            writer = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(O_NONBLOCK)
                .open(pipe)
                .ok();
            writer.is_some()
        },
        Duration::from_secs(10),
        "the export to open the archived log",
    );
    writer.unwrap()
}

fn log_dir(dirs: &Dirs, project: &Path) -> PathBuf {
    let logs = dirs.claude.join("projects").join(encode_project(project));
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::create_dir_all(project).unwrap();
    logs
}

#[test]
fn a_blocked_export_does_not_delay_another_sessions_frames() {
    let tmp = TempDir::new();
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    std::fs::create_dir_all(dirs.claude.join("sessions")).unwrap();
    let archive = dirs.app.join("archive");
    std::fs::create_dir_all(&archive).unwrap();
    let pipe = archive.join("slow.jsonl");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success(), "mkfifo");
    let b = tmp.join("b");
    let mixed = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let log_b = log_dir(&dirs, &b).join("sb.jsonl");
    std::fs::write(
        &log_b,
        mixed.replace("/Users/dev/demo", &b.to_string_lossy()),
    )
    .unwrap();
    let hub = Hub::new(HubConfig {
        dirs,
        project: b.clone(),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (ida, rxa) = hub.connect();
    let (idb, rxb) = hub.connect();
    let sub = json!({"type": "subscribe", "sub": "main", "project": b, "history": "tail"});
    hub.receive(idb, &sub.to_string());
    for _ in 0..3 {
        hub.tick();
    }
    let asker = {
        let hub = hub.clone();
        let ask = json!({"type": "export", "session": "slow", "format": "md"}).to_string();
        std::thread::spawn(move || hub.receive(ida, &ask))
    };
    // the export is now reading the log, and waits for data while `writer` is open
    let writer = writer_once_read(&pipe);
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
    let still_reading = !asker.is_finished();
    // the end of the log: the export finishes, and with the old code the hub's lock comes
    // free, so the ticker stops and the test fails rather than hangs
    drop(writer);
    stop.store(true, Ordering::Relaxed);
    let _ = ticker.join();
    let _ = asker.join();
    let frame = got.expect("session b's new line while the export waited");
    assert_eq!(frame["events"][0]["kind"], "ToolCall");
    assert!(
        still_reading,
        "the export was still reading the log meanwhile"
    );
    // and it was answered
    let answered = rxa
        .try_iter()
        .map(|t| serde_json::from_str::<Value>(&t).unwrap())
        .any(|f| f["type"] == "export" || f["type"] == "error");
    assert!(answered, "the export got an answer");
}
