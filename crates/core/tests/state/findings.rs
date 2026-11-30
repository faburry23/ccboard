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
