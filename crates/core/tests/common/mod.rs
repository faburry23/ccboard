//! Helpers shared by the core's integration tests.
#![allow(dead_code)]

use std::path::PathBuf;

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
use ccboard_core::model::{Event, EventBody};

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
        // Canonical, so it compares equal to what the locator resolves (/private/var on macOS).
        Self(std::fs::canonicalize(&dir).unwrap())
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
