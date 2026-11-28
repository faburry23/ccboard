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
