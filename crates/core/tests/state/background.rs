use ccboard_core::state::Slice;
use serde_json::{Value, json};

use super::{events_of, state_of, state_of_events};

#[test]
fn tasks_start_and_end() {
    let ts = |s: u32| format!("2026-11-24T10:00:{s:02}.000Z");
    let lines: Vec<Value> = vec![
        json!({"type": "user", "timestamp": ts(0), "message": {"content": "build it"}}),
        json!({"type": "assistant", "timestamp": ts(1), "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash",
               "input": {"command": "make all", "description": "Build everything", "run_in_background": true}}]}}),
        json!({"type": "user", "timestamp": ts(1), "message": {"content": [{"type": "tool_result", "tool_use_id": "t1",
               "content": "Command running in background with ID: bg1. Output is being written to: /tmp/bg1.output. You will"}]},
               "toolUseResult": {"stdout": "", "backgroundTaskId": "bg1"}}),
        json!({"type": "user", "timestamp": ts(9), "message": {"content":
               "<task-notification><task-id>bg1</task-id><status>failed</status><summary>Background command \"Build everything\" failed (exit code 2)</summary></task-notification>"}}),
    ];
    let (state, _, _) = state_of_events(events_of(lines));
    let t = &state.background.all()[0];
    assert_eq!(
        (t.task_id.as_str(), t.status.as_str(), t.exit_code),
        ("bg1", "failed", Some(2))
    );
    assert_eq!(
        (t.label.as_str(), t.output_path.as_deref()),
        ("Build everything", Some("/tmp/bg1.output"))
    );
    assert_eq!(state.background.running(), 0);
    insta::assert_json_snapshot!("background", state.background.snapshot());
}

#[test]
fn a_notification_for_an_unknown_task_changes_nothing() {
    let (state, _, _) = state_of("mixed.jsonl");
    assert!(state.background.all().is_empty());
}

#[test]
fn a_restarted_task_keeps_its_place() {
    // review STA-13: Rust moved it to the end, the board keeps a known key where it was,
    // so the tasks pane's order changed on a reconnect
    use ccboard_core::model::{BackgroundStart, Event, EventBody};
    use ccboard_core::state::Slice;
    use ccboard_core::state::background::Background;
    let start = |seq: u64, id: &str| Event {
        turn: 1,
        seq,
        ts: None,
        sidechain: false,
        uuid: None,
        body: EventBody::BackgroundStart(BackgroundStart {
            task_id: id.into(),
            command: format!("run {id} at {seq}"),
            ..Default::default()
        }),
    };
    let mut bg = Background::default();
    for (seq, id) in [(1, "a"), (2, "b"), (3, "a")] {
        bg.apply(&start(seq, id));
    }
    let order: Vec<(&str, u64)> = bg
        .all()
        .iter()
        .map(|t| (t.task_id.as_str(), t.seq))
        .collect();
    assert_eq!(order, [("a", 3), ("b", 2)]);
}
