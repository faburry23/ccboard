use ccboard_core::adapter::Adapter;
use ccboard_core::state::Slice;

use super::{common, state_of};

#[test]
fn everything_that_needed_the_user() {
    let (state, _, _) = state_of("mixed.jsonl");
    let kinds: Vec<&str> = state.errors.all().map(|e| e.kind.as_str()).collect();
    for kind in ["failed", "denied", "api-error", "interrupted", "compacted"] {
        assert!(kinds.contains(&kind), "{kind} in {kinds:?}");
    }
    let failed = state.errors.all().find(|e| e.kind == "failed").unwrap();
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
    assert!(state.errors.all().any(|e| e.kind == "interrupted"));
}

#[test]
fn errors_are_a_capped_keyed_list_and_each_new_one_is_small() {
    // review.md B.3: the slice was sent whole on every entry (O(n²) bytes over a session)
    use ccboard_core::model::{Event, EventBody, Finding, FindingKind, FindingLevel};
    use ccboard_core::state::{MAX_ENTRIES, Op, State};
    let finding = |i: u64| Event {
        turn: 1 + (i / 100) as u32,
        seq: i,
        ts: None,
        sidechain: false,
        uuid: None,
        body: EventBody::Finding(Finding {
            kind: FindingKind::Danger,
            level: FindingLevel::Danger,
            text: "rm -rf outside the project".into(),
            detail: "rm -rf /tmp/elsewhere".into(),
            call_id: Some(format!("toolu_{i}")),
        }),
    };
    // through the whole State, as in the case that took 59 s (TODO.md, 2026-11-29); each
    // call gets its result, as in a real log (the questions slice holds danger findings
    // only until their call's result: review.md B.14)
    let result = |i: u64| Event {
        seq: i,
        body: EventBody::ToolResult(ccboard_core::model::ToolResult {
            tool_use_id: format!("toolu_{i}"),
            ..Default::default()
        }),
        ..finding(i)
    };
    let mut state = State::default();
    let started = std::time::Instant::now();
    let mut last = Vec::new();
    for i in 0..(MAX_ENTRIES + 3) as u64 {
        last = state.apply(&finding(i));
        last.retain(|d| d.slice == "errors");
        state.apply(&result(i));
    }
    let errors = &state.errors;
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{} entries took {:?}",
        MAX_ENTRIES + 3,
        started.elapsed()
    );
    assert_eq!(errors.all().count(), MAX_ENTRIES);
    assert_eq!(errors.dropped(), 3);
    let snap = errors.snapshot();
    assert_eq!(snap["dropped"], 3);
    assert_eq!(snap["entries"][0]["id"], 3, "the oldest kept is number 3");
    assert!(snap.get("counts").is_none(), "the board counts the entries");
    // the last apply: one remove (with the new total) and one upsert of the new entry
    assert!(matches!(
        &last[0].op,
        Op::Remove { key, dropped: Some(3) } if key == "2"
    ));
    let Op::Upsert { key, value } = &last[1].op else {
        panic!("{:?}", last[1]);
    };
    assert_eq!(key, &(MAX_ENTRIES + 2).to_string());
    assert!(value.to_string().len() < 2048, "one entry, not the slice");
}

#[test]
fn a_finding_and_a_failed_result_on_one_line_are_two_entries() {
    // the key is the entry's number: entries that share a log line do not overwrite
    let (state, _, _) = state_of("mixed.jsonl");
    let ids: Vec<u64> = state.errors.all().map(|e| e.id).collect();
    assert_eq!(ids, (0..ids.len() as u64).collect::<Vec<_>>());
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

#[test]
fn a_failed_call_keeps_a_bounded_detail() {
    // review STA-7: each entry held the call's whole output; 50 failing runs of a 1 MB
    // test log were 50 MB in the slice, and a `set` sent them all at once
    use ccboard_core::model::{Event, EventBody, ToolCall, ToolResult};
    use ccboard_core::state::State;
    let at = |seq: u64, body: EventBody| Event {
        turn: 1,
        seq,
        ts: None,
        sidechain: false,
        uuid: None,
        body,
    };
    let output: String = (0..20_000)
        .map(|i| format!("line {i} of the test log\n"))
        .collect();
    let mut state = State::default();
    state.apply(&at(
        1,
        EventBody::ToolCall(ToolCall {
            id: "t1".into(),
            name: "Bash".into(),
            summary: "$ cargo test".into(),
            ..Default::default()
        }),
    ));
    state.apply(&at(
        2,
        EventBody::ToolResult(ToolResult {
            tool_use_id: "t1".into(),
            content: output.clone(),
            is_error: true,
            exit_code: Some(101),
            ..Default::default()
        }),
    ));
    let entry = state.errors.all().find(|e| e.kind == "failed").unwrap();
    assert!(
        entry.detail.len() <= 16 * 1024,
        "{} bytes kept of {}",
        entry.detail.len(),
        output.len()
    );
    assert!(entry.detail.starts_with("line 0 of"), "the start stays");
    assert!(entry.detail.contains("line 19999 of"), "the end stays");
}
