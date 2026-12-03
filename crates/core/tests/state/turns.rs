use ccboard_core::state::Slice;

use super::state_of;

#[test]
fn counts_match_the_reference_on_mixed() {
    let (state, _, _) = state_of("mixed.jsonl");
    let rows: Vec<(u32, u32, u32, u32, u64)> = state
        .turns
        .all()
        .map(|t| {
            (
                t.commands,
                t.edits,
                t.tools,
                t.errors,
                (t.duration_ms.unwrap() as f64 / 100.0).round() as u64,
            )
        })
        .collect();
    // the reference's turns pane: $5 ✎2 •1 ✗2 10.0s / •1 7.1s / $1 3.3s
    assert_eq!(
        rows,
        [(5, 2, 1, 2, 100), (0, 0, 1, 0, 71), (1, 0, 0, 0, 33)]
    );
    let one = state.turns.get(1).unwrap();
    let files: Vec<(&str, [u64; 2])> = one.files.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(
        files,
        [
            ("/Users/dev/demo/hello.py", [1, 1]),
            ("/Users/dev/demo/test_hello.py", [2, 0])
        ]
    );
    assert_eq!(
        (one.tests.as_deref(), one.tests_ok, one.failed),
        (Some("1 passed"), Some(true), 1)
    );
    assert_eq!(one.running, 0);
}

#[test]
fn snapshot() {
    let (state, _, _) = state_of("mixed.jsonl");
    insta::assert_json_snapshot!("turns", state.turns.snapshot());
}

#[test]
fn deltas_name_the_turn() {
    let (_, deltas, _) = state_of("mixed.jsonl");
    let keys: Vec<String> = deltas
        .iter()
        .filter(|d| d.slice == "turns")
        .filter_map(|d| match &d.op {
            ccboard_core::state::Op::Upsert { key, .. } => Some(key.clone()),
            _ => None,
        })
        .collect();
    assert!(keys.contains(&"1".to_string()) && keys.contains(&"3".to_string()));
}

#[test]
fn a_huge_prompt_is_sent_short_with_every_change_of_its_turn() {
    // review STA-6: `prompt` and `preview` were the whole prompt, sent twice with every
    // upsert of the turn (each call, result, answer and usage)
    use ccboard_core::model::{Event, EventBody, ToolCall, UserPrompt};
    use ccboard_core::state::State;
    let pasted = "log line\n".repeat(25_000); // 225 KB
    let mut state = State::default();
    let at = |seq: u64, body: EventBody| Event {
        turn: 1,
        seq,
        ts: None,
        sidechain: false,
        uuid: None,
        body,
    };
    let prompt = at(
        1,
        EventBody::UserPrompt(UserPrompt {
            text: pasted.clone(),
            ..Default::default()
        }),
    );
    state.apply(&prompt);
    let call = at(
        2,
        EventBody::ToolCall(ToolCall {
            id: "c1".into(),
            name: "Bash".into(),
            ..Default::default()
        }),
    );
    let deltas = state.apply(&call);
    let turn = deltas
        .iter()
        .find(|d| d.slice == "turns")
        .map(|d| serde_json::to_value(d).unwrap())
        .unwrap();
    let text = |k: &str| turn["value"][k].as_str().unwrap().chars().count();
    assert!(text("preview") <= 300, "preview: {} chars", text("preview"));
    assert!(
        text("prompt") <= 8 * 1024 + 1,
        "prompt: {} chars",
        text("prompt")
    );
    assert!(
        turn["value"]["prompt"]
            .as_str()
            .unwrap()
            .starts_with("log line")
    );
}
