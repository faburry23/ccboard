use ccboard_core::state::Slice;

use super::state_of;

#[test]
fn where_the_time_went() {
    let (state, _, _) = state_of("mixed.jsonl");
    let one = state.timing.get(1).unwrap();
    let total: u64 = one.by_kind.values().sum();
    assert_eq!(
        total,
        (one.end_ms - one.start_ms) as u64,
        "tools plus model is the whole turn"
    );
    assert!(one.by_kind["bash"] > 0 && one.by_kind.contains_key("model"));
    assert!(one.waiting_ms > 0, "the gap until turn 2");
    insta::assert_json_snapshot!("timing", state.timing.snapshot());
}
