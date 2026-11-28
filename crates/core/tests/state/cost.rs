use ccboard_core::state::Slice;
use serde_json::json;

use super::{events_of, state_of_events};

fn lines() -> Vec<serde_json::Value> {
    let msg = |turn_text: &str, cache_read: u64| {
        vec![
            json!({"type": "user", "timestamp": "2026-11-24T10:00:00.000Z", "message": {"content": turn_text}}),
            json!({"type": "assistant", "timestamp": "2026-11-24T10:00:01.000Z", "apiBlockIndex": 0,
                   "message": {"model": "claude-opus-5-5", "stop_reason": "end_turn",
                               "usage": {"input_tokens": 10, "output_tokens": 200, "cache_read_input_tokens": cache_read,
                                         "cache_creation_input_tokens": 1000},
                               "content": [{"type": "text", "text": "hi"}]}}),
        ]
    };
    let mut out = msg("one", 50_000);
    out.push(json!({"type": "cost-state", "totalCostUSD": 1.2345, "totalAPIDuration": 65000, "totalDuration": 125000,
        "totalLinesAdded": 40, "totalLinesRemoved": 3,
        "modelUsage": {"claude-opus-5-5": {"inputTokens": 10, "outputTokens": 200, "cacheReadInputTokens": 50000,
                                           "cacheCreationInputTokens": 1000, "costUSD": 1.2345}}}));
    out.extend(msg("two", 60_000));
    out.extend(msg("three", 70_000));
    out
}

#[test]
fn totals_estimate_context_and_forecast() {
    let (state, _, _) = state_of_events(events_of(lines()));
    let c = &state.cost;
    assert_eq!(c.saved.as_ref().unwrap().total_usd, 1.2345);
    assert!(c.since_saved > 0.0 && (c.total_usd - 1.2345 - c.since_saved).abs() < 1e-9);
    assert_eq!((c.context, c.window), (71_010, 200_000));
    assert_eq!(c.per_turn.len(), 3);
    assert_eq!(c.turns_to_compact, Some(11)); // (184,000 - 71,010) / 10,000
    let turn_cost = state.turns.get(2).unwrap().cost_usd.unwrap();
    assert!(turn_cost > 0.0);
}

#[test]
fn compaction_resets_the_gauge() {
    let mut lines = lines();
    lines.push(json!({"type": "system", "subtype": "compact_boundary", "compactMetadata": {"trigger": "auto", "preTokens": 70000, "postTokens": 9000}}));
    let (state, _, _) = state_of_events(events_of(lines));
    assert_eq!((state.cost.context, state.cost.turns_to_compact), (0, None));
}

#[test]
fn snapshot() {
    let (state, _, _) = state_of_events(events_of(lines()));
    insta::assert_json_snapshot!("cost", state.cost.snapshot());
}
