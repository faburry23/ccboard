use ccboard_core::state::Slice;
use serde_json::json;

use super::{events_of, state_of, state_of_events};

#[test]
fn answered_question_is_cleared_and_its_answers_kept() {
    let (state, _, _) = state_of("questions.jsonl");
    let q = &state.questions;
    assert!(q.open.is_empty());
    assert!(q.answered.contains(&(
        "Which test runner should the demo use?".to_string(),
        "pytest".to_string()
    )));
    insta::assert_json_snapshot!("questions", q.snapshot());
}

#[test]
fn an_unanswered_question_is_open_until_a_new_prompt() {
    let ask = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "q1", "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Which?", "header": "H", "options": [{"label": "a"}, {"label": "b"}]}]}}]}});
    let (state, _, _) = state_of_events(events_of(vec![
        json!({"type": "user", "message": {"content": "go"}}),
        ask.clone(),
    ]));
    assert_eq!(state.questions.open.len(), 1);
    assert_eq!(
        state.questions.open[0].questions[0]["options"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let later = vec![
        json!({"type": "user", "message": {"content": "go"}}),
        ask,
        json!({"type": "user", "message": {"content": "never mind"}}),
    ];
    let (state, _, _) = state_of_events(events_of(later));
    assert!(state.questions.open.is_empty());
}

#[test]
fn risks_without_a_result_are_capped_at_the_newest_50() {
    // review.md B.14: 5,000 danger findings for calls that never finish took 41 s through
    // State (the slice is sent whole on each change); now it keeps the newest 50
    use ccboard_core::model::{Event, EventBody, Finding, FindingKind, FindingLevel};
    use ccboard_core::state::State;
    use ccboard_core::state::questions::RISKS_MAX;
    let finding = |i: u64| Event {
        turn: 1,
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
    let mut state = State::default();
    let started = std::time::Instant::now();
    for i in 0..5_000 {
        state.apply(&finding(i));
    }
    // under 1 s in --release (0.13 s on the owner's Mac); a debug build serializes the
    // 50 kept findings on each change about eight times slower
    let limit = if cfg!(debug_assertions) { 5 } else { 1 };
    assert!(
        started.elapsed() < std::time::Duration::from_secs(limit),
        "took {:?}",
        started.elapsed()
    );
    let risks = &state.questions.risks;
    assert_eq!(risks.len(), RISKS_MAX);
    assert!(risks.contains_key("toolu_4999") && risks.contains_key("toolu_4950"));
    assert!(!risks.contains_key("toolu_4949"));
}
