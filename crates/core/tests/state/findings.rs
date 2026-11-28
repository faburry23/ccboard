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
    assert_eq!(state.findings.all()[0].turn, 2);
    assert_eq!(state.context.secrets, 1, "the context slice counts secrets");
    assert_eq!(state.errors.all()[0].kind, "secret");
    insta::assert_json_snapshot!("findings", state.findings.snapshot());
}
