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
