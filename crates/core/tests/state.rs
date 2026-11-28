//! Derived state: one module per slice, driven by fixtures; snapshots with insta.

mod common;

#[path = "state/background.rs"]
mod background;
#[path = "state/calls.rs"]
mod calls;
#[path = "state/context.rs"]
mod context;
#[path = "state/cost.rs"]
mod cost;
#[path = "state/diffs.rs"]
mod diffs;
#[path = "state/errors.rs"]
mod errors;
#[path = "state/files.rs"]
mod files;
#[path = "state/findings.rs"]
mod findings;
#[path = "state/git.rs"]
mod git;
#[path = "state/questions.rs"]
mod questions;
#[path = "state/tests.rs"]
mod tests;
#[path = "state/timing.rs"]
mod timing;
#[path = "state/todos.rs"]
mod todos;
#[path = "state/turns.rs"]
mod turns;
#[path = "state/web.rs"]
mod web;

use ccboard_core::model::Event;
use ccboard_core::state::{Delta, State};

/// The state after every event of a fixture, and the deltas it produced.
pub fn state_of(fixture: &str) -> (State, Vec<Delta>, Vec<Event>) {
    let (_, events) = common::parse(fixture);
    state_of_events(events)
}

/// The state after these events.
pub fn state_of_events(events: Vec<Event>) -> (State, Vec<Delta>, Vec<Event>) {
    let mut state = State::default();
    let deltas = state.apply_all(&events);
    (state, deltas, events)
}

/// The events of log lines given as JSON values.
pub fn events_of(lines: Vec<serde_json::Value>) -> Vec<Event> {
    let mut adapter = ccboard_core::adapter::claude::ClaudeAdapter::new();
    lines
        .into_iter()
        .flat_map(|l| common::feed_json(&mut adapter, l))
        .collect()
}

#[test]
fn every_slice_has_a_snapshot_and_unknown_ones_none() {
    let (state, deltas, _) = state_of("mixed.jsonl");
    for name in ccboard_core::state::SLICES {
        assert!(state.snapshot(name).is_some(), "{name}");
    }
    assert!(state.snapshot("nope").is_none());
    assert!(
        deltas
            .iter()
            .all(|d| ccboard_core::state::SLICES.contains(&d.slice))
    );
}
