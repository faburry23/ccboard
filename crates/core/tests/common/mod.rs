//! Helpers shared by the core's integration tests.
#![allow(dead_code)]

use std::io::Write;
use std::path::PathBuf;

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
use ccboard_core::model::{Event, EventBody};
use serde_json::{Value, json};

/// The repository's `tests/fixtures` folder.
pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

/// Every event of one fixture, and the adapter that made them.
pub fn parse(name: &str) -> (ClaudeAdapter, Vec<Event>) {
    let bytes = std::fs::read(fixtures().join(name)).unwrap();
    parse_bytes(&bytes)
}

/// Every event of some log bytes, one line at a time.
pub fn parse_bytes(bytes: &[u8]) -> (ClaudeAdapter, Vec<Event>) {
    let mut adapter = ClaudeAdapter::new();
    let mut events = Vec::new();
    for line in bytes.split(|b| *b == b'\n') {
        events.extend(adapter.feed(line));
    }
    (adapter, events)
}

/// The events of one JSON value fed as a line.
pub fn feed_json(adapter: &mut ClaudeAdapter, value: serde_json::Value) -> Vec<Event> {
    adapter.feed(value.to_string().as_bytes())
}

/// The bodies of the events, for matching on variants.
pub fn bodies(events: &[Event]) -> Vec<&EventBody> {
    events.iter().map(|e| &e.body).collect()
}

/// The payloads of every event of one variant: `of!(events, UserPrompt)`.
#[macro_export]
macro_rules! of {
    ($events:expr, $variant:ident) => {
        $events
            .iter()
            .filter_map(|e| match &e.body {
                ccboard_core::model::EventBody::$variant(x) => Some(x),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
}

/// The events (with their envelope) of one variant.
#[macro_export]
macro_rules! events_of {
    ($events:expr, $variant:ident) => {
        $events
            .iter()
            .filter(|e| matches!(e.body, ccboard_core::model::EventBody::$variant(_)))
            .collect::<Vec<_>>()
    };
}

/// A folder under the system's temp folder, removed when dropped.
pub struct TempDir(pub PathBuf);

impl TempDir {
    /// A new empty folder.
    pub fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let dir =
            std::env::temp_dir().join(format!("ccboard-test-{}-{n}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Canonical, so it compares equal to what the locator resolves (/private/var on macOS;
        // the long name for RUNNER~1 on Windows), without the `\\?\` that Windows puts in
        // front: Claude Code's logs and git name a folder as `C:\...`.
        Self(ccboard_core::paths::canonical(&dir).unwrap())
    }

    /// A path inside the folder.
    pub fn join(&self, part: &str) -> PathBuf {
        self.0.join(part)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A speed budget for the opt-in bench (`make bench`): the owner's Mac's figure, times
/// `CCBOARD_BENCH_SLACK` when set. CI sets 1.5: GitHub's shared macOS runners vary by a
/// third from run to run, and the budgets leave about 15 % (bench.yml).
pub fn budget(on_the_mac: f64) -> f64 {
    let slack = std::env::var("CCBOARD_BENCH_SLACK")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|s| *s >= 1.0)
        .unwrap_or(1.0);
    on_the_mac * slack
}

/// A path as it goes inside a JSON string: a fixture's `/Users/dev/demo` replaced by a
/// Windows path needs its `\` written `\\`.
pub fn in_json(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

/// Waits until `cond` holds, checking often, failing after `timeout`.
pub fn wait_until(mut cond: impl FnMut() -> bool, timeout: std::time::Duration, what: &str) {
    let deadline = std::time::Instant::now() + timeout;
    while !cond() {
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5)); // the poll interval, not a wait
    }
}

/// Sets a file's modification time to `secs` seconds since 1970.
pub fn set_mtime(path: &std::path::Path, secs: f64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(secs);
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// Appends bytes to a file, creating it.
pub fn append(path: &std::path::Path, data: &[u8]) {
    use std::io::Write;
    let mut file = std::fs::File::options()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    file.write_all(data).unwrap();
}

/// A big made-up log: `groups` of three lines (prompt, Bash call, a result of
/// `output_bytes`) shaped like the fixtures; (bytes written, lines).
pub fn write_big_log(path: &std::path::Path, groups: usize, output_bytes: usize) -> (u64, usize) {
    let fixture = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let envelope: Value = serde_json::from_str(fixture.lines().next().unwrap()).unwrap();
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let output: String = "x".repeat(output_bytes - 1) + "\n";
    let mut lines = 0;
    for g in 0..groups {
        let id = format!("toolu_{g}");
        let ts = format!("2026-11-24T10:{:02}:{:02}.000Z", (g / 60) % 60, g % 60);
        let with = |extra: Value| {
            let mut line = envelope.clone();
            line.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            line["timestamp"] = json!(ts);
            line
        };
        let prompt = with(
            json!({"type": "user", "message": {"role": "user", "content": format!("prompt {g}")}}),
        );
        let call = with(
            json!({"type": "assistant", "message": {"role": "assistant", "stop_reason": "tool_use",
            "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "make test"}}]}}),
        );
        let result = with(json!({"type": "user",
            "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": output, "is_error": false}]},
            "toolUseResult": {"stdout": output, "stderr": "", "interrupted": false}}));
        for line in [prompt, call, result] {
            serde_json::to_writer(&mut file, &line).unwrap();
            file.write_all(b"\n").unwrap();
            lines += 1;
        }
    }
    file.flush().unwrap();
    (std::fs::metadata(path).unwrap().len(), lines)
}

/// This process's resident set size, in bytes.
pub fn rss() -> u64 {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let pid = Pid::from_u32(std::process::id());
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map_or(0, |p| p.memory())
}
