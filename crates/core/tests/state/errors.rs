use ccboard_core::adapter::Adapter;
use ccboard_core::state::Slice;

use super::{common, state_of};

#[test]
fn everything_that_needed_the_user() {
    let (state, _, _) = state_of("mixed.jsonl");
    let kinds: Vec<&str> = state.errors.all().iter().map(|e| e.kind.as_str()).collect();
    for kind in ["failed", "denied", "api-error", "interrupted", "compacted"] {
        assert!(kinds.contains(&kind), "{kind} in {kinds:?}");
    }
    let failed = state
        .errors
        .all()
        .iter()
        .find(|e| e.kind == "failed")
        .unwrap();
    assert!(
        failed.title.starts_with("$ ") && failed.title.ends_with("(exit 2)"),
        "{}",
        failed.title
    );
    insta::assert_json_snapshot!("errors", state.errors.snapshot());
}

#[test]
fn a_second_result_interruption_shows() {
    let (state, _, _) = state_of("interrupted.jsonl");
    assert!(state.errors.all().iter().any(|e| e.kind == "interrupted"));
}

#[test]
fn log_format_drift_is_one_entry() {
    let (adapter, events) = common::parse("drift.jsonl");
    let (mut state, _, _) = super::state_of_events(events);
    let deltas = state.set_skipped(adapter.skipped());
    assert_eq!(deltas.len(), 1);
    assert!(state.errors.drift.contains("unknown shape"));
    assert!(
        state.set_skipped(adapter.skipped()).is_empty(),
        "unchanged: no delta"
    );
}
