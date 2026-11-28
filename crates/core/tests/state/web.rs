use ccboard_core::state::Slice;
use ccboard_core::state::status::CallStatus;
use ccboard_core::state::web::host;
use serde_json::json;

use super::{events_of, state_of_events};

#[test]
fn fetches_and_searches() {
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "look it up"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "f1", "name": "WebFetch", "input": {"url": "https://tauri.app/start/", "prompt": "x"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "f1", "content": "page"}]},
               "toolUseResult": {"url": "https://tauri.app/start/", "code": 200, "bytes": 5120, "durationMs": 340}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "s1", "name": "WebSearch", "input": {"query": "tauri tray"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "s1", "content": "results"}]},
               "toolUseResult": {"query": "tauri tray", "durationSeconds": 1.5,
                                 "results": [{"content": [{"title": "Tray", "url": "https://v2.tauri.app/learn/system-tray/"}]}]}}),
    ]);
    let (state, _, _) = state_of_events(events);
    let w = state.web.all();
    assert_eq!(
        (
            w[0].host.as_deref(),
            w[0].code,
            w[0].bytes,
            w[0].duration_ms
        ),
        (Some("tauri.app"), Some(200), Some(5120), Some(340))
    );
    assert_eq!(w[0].status, CallStatus::Ok);
    assert_eq!(
        (w[1].target.as_str(), w[1].duration_ms, w[1].hits.len()),
        ("tauri tray", Some(1500), 1)
    );
    insta::assert_json_snapshot!("web", state.web.snapshot());
    assert_eq!(host("http://a.b:8080/x?y"), Some("a.b:8080".into()));
}
