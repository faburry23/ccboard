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

#[test]
fn a_call_without_a_result_stops_running_at_the_next_prompt() {
    // review STA-11: the calls slice marks it stale; the turns slice kept ◐ and the diff
    // "running" for good (a session killed, then resumed)
    use ccboard_core::model::{Event, EventBody, ToolCall, UserPrompt};
    use ccboard_core::state::State;
    let at = |turn: u32, seq: u64, body: EventBody| Event {
        turn,
        seq,
        ts: None,
        sidechain: false,
        uuid: None,
        body,
    };
    let prompt = |turn: u32, seq: u64| {
        at(
            turn,
            seq,
            EventBody::UserPrompt(UserPrompt {
                text: format!("p{turn}"),
                ..Default::default()
            }),
        )
    };
    let mut state = State::default();
    state.apply(&prompt(1, 1));
    state.apply(&at(
        1,
        2,
        EventBody::ToolCall(ToolCall {
            id: "e1".into(),
            name: "Edit".into(),
            input: serde_json::json!({"file_path": "/p/a.py", "old_string": "a", "new_string": "b"}),
            ..Default::default()
        }),
    ));
    assert_eq!(state.turns.get(1).unwrap().running, 1);
    let deltas = state.apply(&prompt(2, 3));
    assert_eq!(state.turns.get(1).unwrap().running, 0, "turn 1 is over");
    assert!(!state.diffs.get("e1").unwrap().running, "the diff is over");
    let sent: Vec<&str> = deltas.iter().map(|d| d.slice).collect();
    assert!(sent.contains(&"diffs"), "the board hears it: {sent:?}");
}

#[test]
fn calls_that_never_get_a_result_are_not_kept_for_good() {
    // review STA-12: five slices each kept every pending call, Write's whole content
    // included, and never let go of those that got no result
    use ccboard_core::model::{Event, EventBody, ToolCall, UserPrompt};
    use ccboard_core::state::State;
    let at = |turn: u32, seq: u64, body: EventBody| Event {
        turn,
        seq,
        ts: None,
        sidechain: false,
        uuid: None,
        body,
    };
    let mut state = State::default();
    let mut seq = 0;
    for turn in 1..=50u32 {
        seq += 1;
        let prompt = EventBody::UserPrompt(UserPrompt {
            text: format!("p{turn}"),
            ..Default::default()
        });
        state.apply(&at(turn, seq, prompt));
        for (name, input) in [
            ("Read", serde_json::json!({"file_path": "/p/a.py"})),
            (
                "Write",
                serde_json::json!({"file_path": "/p/b.py", "content": "x\n"}),
            ),
        ] {
            seq += 1;
            let call = EventBody::ToolCall(ToolCall {
                id: format!("{name}{turn}"),
                name: name.into(),
                input,
                ..Default::default()
            });
            state.apply(&at(turn, seq, call));
        }
    }
    // the newest two turns' calls may still get their result (a queued prompt starts a
    // turn while calls are in flight); older ones never will
    for (slice, n) in state.pending_calls() {
        assert!(n <= 4, "{slice} keeps {n} calls with no result");
    }
    // git and errors need only what can change a file / the call's title
    assert!(
        state.git.pending() <= 2,
        "git keeps Reads: {}",
        state.git.pending()
    );
}
