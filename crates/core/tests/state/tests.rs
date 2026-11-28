use ccboard_core::state::Slice;

use super::state_of;

#[test]
fn test_runs_from_commands() {
    let (state, _, _) = state_of("mixed.jsonl");
    let runs = state.tests.all();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        (
            runs[0].run.framework.as_str(),
            runs[0].run.passed,
            runs[0].ok
        ),
        ("pytest", 1, true)
    );
    let (claims, _, _) = state_of("claims.jsonl");
    assert!(
        claims
            .tests
            .all()
            .iter()
            .any(|r| r.run.failed == 3 && !r.ok)
    );
}

#[test]
fn snapshot() {
    let (state, _, _) = state_of("claims.jsonl");
    insta::assert_json_snapshot!("tests", state.tests.snapshot());
}
