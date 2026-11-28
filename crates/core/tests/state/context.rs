use ccboard_core::state::Slice;
use serde_json::{Value, json};

use super::{events_of, state_of_events};

fn att(a: Value) -> Value {
    json!({"type": "attachment", "timestamp": "2026-11-24T10:00:01.000Z", "attachment": a})
}

#[test]
fn what_claude_has_loaded() {
    let events = events_of(vec![
        json!({"type": "permission-mode", "permissionMode": "auto"}),
        json!({"type": "mode", "mode": "normal"}),
        att(
            json!({"type": "model", "identity": {"modelId": "claude-opus-5-5", "marketingName": "Opus 5.5"}}),
        ),
        att(
            json!({"type": "mcp_instructions_delta", "addedNames": ["claude-in-chrome", "docs"], "removedNames": []}),
        ),
        att(json!({"type": "mcp_instructions_delta", "addedNames": [], "removedNames": ["docs"]})),
        att(json!({"type": "skill_listing", "names": ["a:b", "c"]})),
        att(json!({"type": "invoked_skills", "skills": [{"name": "c"}]})),
        att(json!({"type": "invoked_skills", "skills": [{"name": "c"}]})),
        att(json!({"type": "environment", "snapshot": {"platform": "darwin"}})),
    ]);
    let (state, _, _) = state_of_events(events);
    let c = &state.context;
    assert_eq!(
        (c.model.as_deref(), c.model_id.as_deref()),
        (Some("Opus 5.5"), Some("claude-opus-5-5"))
    );
    assert_eq!(
        (c.mode.as_deref(), c.permission.as_deref()),
        (Some("normal"), Some("auto"))
    );
    assert_eq!(c.mcp.iter().collect::<Vec<_>>(), ["claude-in-chrome"]);
    assert_eq!(
        (c.skills.len(), c.skills_used.clone()),
        (2, vec!["c".to_string()])
    );
    assert_eq!(c.environment, ["platform: darwin"]);
    insta::assert_json_snapshot!("context", c.snapshot());
}
