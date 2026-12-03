use ccboard_core::model::FindingLevel;
use ccboard_core::state::Slice;
use ccboard_core::state::status::CallStatus;
use serde_json::json;

use super::{events_of, state_of, state_of_events};

#[test]
fn calls_carry_status_duration_and_output() {
    let (state, _, _) = state_of("mixed.jsonl");
    let ok = state.calls.get("toolu_bash_ok").unwrap();
    assert_eq!(
        (ok.status, ok.duration_ms, ok.exit_code),
        (CallStatus::Ok, Some(1500), Some(0))
    );
    assert_eq!(ok.command.as_deref(), Some("python -m pytest -q"));
    assert_eq!(ok.output_head, ["1 passed in 0.01s"]);
    assert_eq!(
        state.calls.get("toolu_bash_fail").unwrap().status,
        CallStatus::Error
    );
    assert_eq!(
        state.calls.get("toolu_grep").unwrap().status,
        CallStatus::Note
    );
    assert_eq!(
        state.calls.get("toolu_denied").unwrap().status,
        CallStatus::Denied
    );
    assert!(state.calls.all().all(|c| c.status != CallStatus::Running));
}

#[test]
fn snapshot() {
    let (state, _, _) = state_of("mixed.jsonl");
    insta::assert_json_snapshot!("calls", state.calls.snapshot());
}

#[test]
fn a_call_left_behind_by_a_new_turn_is_stale_and_risk_never_downgrades() {
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "one"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "rm -rf build"}}]}}),
        json!({"type": "user", "message": {"content": "two"}}),
    ]);
    let (mut state, _, _) = state_of_events(events);
    assert_eq!(state.calls.get("t1").unwrap().status, CallStatus::Stale);
    let finding = |level| ccboard_core::model::Event {
        turn: 1,
        seq: 9,
        ts: None,
        sidechain: false,
        uuid: None,
        body: ccboard_core::model::EventBody::Finding(ccboard_core::model::Finding {
            level,
            call_id: Some("t1".into()),
            ..Default::default()
        }),
    };
    state.apply(&finding(FindingLevel::Danger));
    state.apply(&finding(FindingLevel::Caution));
    assert_eq!(
        state.calls.get("t1").unwrap().risk,
        Some(FindingLevel::Danger)
    );
}

#[test]
fn long_output_keeps_head_and_tail() {
    let output: String = (1..=20).map(|i| format!("line {i}\n")).collect();
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "go"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "seq 20"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": output}]}, "toolUseResult": {"stdout": output}}),
    ]);
    let (state, _, _) = state_of_events(events);
    let c = state.calls.get("t1").unwrap();
    assert_eq!(c.output_head, ["line 1", "line 2", "line 3"]);
    assert_eq!(
        c.output_tail,
        ["line 16", "line 17", "line 18", "line 19", "line 20"]
    );
    assert_eq!(c.output_lines, 20);
}

#[test]
fn a_capped_slice_counts_what_it_dropped() {
    use ccboard_core::model::{Event, EventBody, ToolCall};
    use ccboard_core::state::{MAX_ENTRIES, Op};
    let call = |i: usize| Event {
        turn: 1,
        seq: i as u64,
        ts: None,
        sidechain: false,
        uuid: None,
        body: EventBody::ToolCall(ToolCall {
            id: format!("t{i}"),
            name: "Bash".into(),
            ..Default::default()
        }),
    };
    let (state, deltas, _) = state_of_events((0..MAX_ENTRIES + 3).map(call).collect());
    assert_eq!(state.calls.snapshot()["dropped"], 3);
    let last = deltas
        .iter()
        .rev()
        .find_map(|d| match &d.op {
            Op::Remove { key, dropped } if d.slice == "calls" => Some((key.clone(), *dropped)),
            _ => None,
        })
        .unwrap();
    assert_eq!(last, ("t2".to_string(), Some(3)));
}

#[test]
fn a_long_output_line_is_kept_cut_and_said_so() {
    // 9.7 (measured 2026-12-03): the head and tail lines were counted but not bounded in
    // length, so 5,000 calls with an 11 KB line each kept 57 MB and sent it as one frame.
    // The full output is read from the log on demand; the slice keeps a preview.
    use ccboard_core::state::calls::LINE_MAX;
    let long = "x".repeat(11_000);
    let output = format!("{long}\nshort\n");
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "go"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "cat big"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": output}]}, "toolUseResult": {"stdout": output}}),
    ]);
    let (state, _, _) = state_of_events(events);
    let c = state.calls.get("t1").unwrap();
    assert_eq!(c.output_head.len(), 2);
    assert_eq!(
        c.output_head[0].chars().count(),
        LINE_MAX + 1,
        "cut, with a mark"
    );
    assert!(c.output_head[0].ends_with('…'));
    assert_eq!(c.output_head[1], "short", "a short line is whole");
    assert!(c.output_cut, "the entry says a line was cut");
    assert_eq!((c.output_lines, c.output_bytes), (2, output.len()));
    let kept: usize = c.output_head.iter().map(String::len).sum();
    assert!(kept < 4_000, "{kept} bytes kept of {}", output.len());
    // a cut line is cut on a character boundary
    let wide = "é".repeat(LINE_MAX + 5);
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "go"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t2", "name": "Bash", "input": {"command": "cat wide"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t2", "content": wide}]}}),
    ]);
    let (state, _, _) = state_of_events(events);
    let c = state.calls.get("t2").unwrap();
    assert_eq!(c.output_head[0].chars().count(), LINE_MAX + 1);
}
