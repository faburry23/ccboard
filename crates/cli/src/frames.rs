//! `ccboard dump-frames <log>`: the frames a board gets when it subscribes to a log, as
//! one JSON array. The board's tests replay this (`tests/fixtures/frames/`); what
//! differs from run to run (the server's pid and start, the log's folder, the status's
//! `since`, which comes from the log file's time) is fixed.

use std::path::Path;
use std::sync::Arc;

use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::{Hub, HubConfig};
use ccboard_core::shell::NoopShell;
use serde_json::{Value, json};

/// The frames for a fresh subscription to `log`.
pub fn frames_of(log: &Path) -> anyhow::Result<Vec<Value>> {
    let scratch = std::env::temp_dir().join(format!("ccboard-dump-{}", std::process::id()));
    let dirs = Dirs {
        claude: scratch.join("claude"),
        app: scratch.join("app"),
    };
    let hub = Hub::new(HubConfig {
        dirs,
        project: scratch.clone(),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (id, rx) = hub.connect();
    let path = ccboard_core::paths::canonical(log)?;
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "main", "session": path, "history": "all"}).to_string(),
    );
    hub.tick();
    // git is read on a worker: its frame (here "not a git repository") comes on a later
    // tick, at most git's own timeout later
    while hub.git_pending() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        hub.tick();
    }
    let mut out = Vec::new();
    while let Ok(text) = rx.try_recv() {
        out.push(normalize(serde_json::from_str(&text)?, &path));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(out)
}

/// 2026-11-28T00:00:00Z, the fixed start written into every fixture.
const SINCE_MS: i64 = 1_795_824_000_000;

fn normalize(mut frame: Value, log: &Path) -> Value {
    if frame["type"] == "welcome" {
        frame["server"] = json!({"version": ccboard_core::VERSION, "pid": 0, "started": "2026-11-28T00:00:00.000Z"});
    }
    let name = log
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if frame["type"] == "session" {
        frame["session"]["path"] = json!(name);
    }
    // inferred from the log file's modification time, which a fresh checkout (CI) sets to
    // the checkout's: the same fixed time as the server's start
    if frame["type"] == "status" && frame["since"].is_number() {
        frame["since"] = json!(SINCE_MS);
    }
    frame
}

pub fn run(log: &Path) -> anyhow::Result<u8> {
    println!("{}", serde_json::to_string_pretty(&frames_of(log)?)?);
    Ok(0)
}
