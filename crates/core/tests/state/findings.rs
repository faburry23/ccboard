use ccboard_core::model::{Event, EventBody, Finding, FindingKind};
use ccboard_core::state::{Slice, State};

#[test]
fn findings_are_listed_with_their_turn() {
    let mut state = State::default();
    let finding = Event {
        turn: 2,
        seq: 7,
        ts: None,
        sidechain: false,
        uuid: None,
        body: EventBody::Finding(Finding {
            kind: FindingKind::Secret,
            text: "token in output".into(),
            ..Finding::default()
        }),
    };
    let deltas = state.apply(&finding);
    assert!(deltas.iter().any(|d| d.slice == "findings"));
    assert_eq!(state.findings.all().next().unwrap().turn, 2);
    assert_eq!(state.context.secrets, 1, "the context slice counts secrets");
    assert_eq!(state.errors.all().next().unwrap().kind, "secret");
    insta::assert_json_snapshot!("findings", state.findings.snapshot());
}

#[test]
fn findings_are_capped_and_keyed_by_their_number() {
    use ccboard_core::state::{MAX_ENTRIES, Op};
    let mut findings = ccboard_core::state::findings::Findings::default();
    let mut last = Vec::new();
    for i in 0..MAX_ENTRIES + 2 {
        last = findings.apply(&Event {
            turn: 1,
            seq: i as u64,
            ts: None,
            sidechain: false,
            uuid: None,
            body: EventBody::Finding(Finding::default()),
        });
    }
    assert_eq!(findings.all().count(), MAX_ENTRIES);
    assert_eq!(findings.snapshot()["dropped"], 2);
    let ops: Vec<_> = last
        .iter()
        .filter(|d| d.slice == "findings")
        .map(|d| &d.op)
        .collect();
    assert!(matches!(ops[0], Op::Remove { key, dropped: Some(2) } if key == "1"));
    assert!(matches!(ops[1], Op::Upsert { key, .. } if key == "5001"));
}

#[test]
fn awaiting_approval_is_not_a_second_finding() {
    // review STA-15: the follower's "awaiting your approval" for a risky call counted as
    // a second danger in errors and findings, and a second flag on the turn
    use ccboard_core::model::{Event, EventBody, Finding, FindingKind, FindingLevel, UserPrompt};
    use ccboard_core::state::State;
    let at = |seq: u64, body: EventBody| Event {
        turn: 1,
        seq,
        ts: None,
        sidechain: false,
        uuid: None,
        body,
    };
    let danger = |text: &str| {
        EventBody::Finding(Finding {
            kind: FindingKind::Danger,
            level: FindingLevel::Danger,
            text: text.into(),
            detail: "rm-recursive · $ rm -rf ~".into(),
            call_id: Some("c1".into()),
        })
    };
    let mut state = State::default();
    state.apply(&at(
        1,
        EventBody::UserPrompt(UserPrompt {
            text: "clean".into(),
            ..Default::default()
        }),
    ));
    state.apply(&at(
        2,
        danger("recursive delete outside the project or of everything"),
    ));
    state.apply(&at(2, danger("awaiting your approval")));
    let errors: Vec<&str> = state.errors.all().map(|e| e.kind.as_str()).collect();
    assert_eq!(
        (
            errors,
            state.findings.all().count(),
            state.turns.get(1).unwrap().flags
        ),
        (vec!["danger"], 1, 1)
    );
}
