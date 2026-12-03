//! The event model survives a JSON round trip and ignores fields it does not know.

use ccboard_core::model::*;
use serde_json::{Value, json};

fn event(body: EventBody) -> Event {
    Event {
        turn: 3,
        seq: 41,
        ts: Some("2026-11-24T15:14:19.928Z".into()),
        sidechain: false,
        uuid: Some("u-1".into()),
        body,
    }
}

fn every_variant() -> Vec<EventBody> {
    let mut data = serde_json::Map::new();
    data.insert("returnCodeInterpretation".into(), json!("No matches found"));
    vec![
        EventBody::UserPrompt(UserPrompt {
            text: "run the tests".into(),
            queued: true,
            images: 1,
        }),
        EventBody::AssistantText(AssistantText {
            text: "Done.".into(),
            r#final: false,
            is_error: true,
            model: "claude-opus-5-5".into(),
        }),
        EventBody::Thinking(Thinking { text: "hmm".into() }),
        EventBody::ToolCall(ToolCall {
            id: "toolu_1".into(),
            name: "Bash".into(),
            input: json!({"command": "uv run pytest -q"}),
            summary: "$ uv run pytest -q".into(),
            caller: Some("direct".into()),
        }),
        EventBody::ToolResult(ToolResult {
            tool_use_id: "toolu_1".into(),
            content: "1 failed".into(),
            is_error: true,
            error_kind: ErrorKind::ExitCode,
            benign_nonzero: Some("No matches found".into()),
            data,
            duration_ms: Some(1200),
            spilled_path: Some("/tmp/tool-results/x.txt".into()),
            tool: Some("Bash".into()),
            exit_code: Some(1),
            interrupted: true,
            images: 2,
        }),
        EventBody::TodoUpdate(TodoUpdate {
            items: vec![TodoItem {
                id: Some("1".into()),
                subject: "write tests".into(),
                status: "in_progress".into(),
                priority: Some(2),
                active_form: Some("Writing tests".into()),
            }],
            source: TodoSource::Tasks,
            carried: true,
        }),
        EventBody::BackgroundStart(BackgroundStart {
            task_id: "b1".into(),
            tool_use_id: "toolu_2".into(),
            kind: BackgroundKind::Monitor,
            label: "watch logs".into(),
            command: "tail -f x".into(),
            output_path: Some("/tmp/b1.out".into()),
            moved: true,
            started: Some("2026-11-24T15:14:20Z".into()),
        }),
        EventBody::BackgroundEvent(BackgroundEvent {
            task_id: "b1".into(),
            tool_use_id: Some("toolu_b1".into()),
            status: Some("failed".into()),
            text: "exited".into(),
            event: "line".into(),
            exit_code: Some(2),
            output_path: Some("/tmp/b1.out".into()),
        }),
        EventBody::Usage(Usage {
            input: 1,
            output: 2,
            cache_read: 3,
            cache_create: 4,
            model: "m".into(),
        }),
        EventBody::CostState(CostState {
            total_usd: 4.21,
            lines_added: 10,
            lines_removed: 5,
            model_usage: serde_json::Map::from_iter([("m".to_string(), json!({"in": 1}))]),
            api_ms: 100,
            wall_ms: 200,
        }),
        EventBody::ContextInfo(ContextInfo {
            kind: ContextKind::SkillUsed,
            text: "pdf".into(),
            items: vec!["pdf".into()],
            removed: vec!["docx".into()],
        }),
        EventBody::Notice(Notice {
            kind: "slash".into(),
            text: "/clear".into(),
        }),
        EventBody::Compaction(Compaction {
            trigger: Some("auto".into()),
            pre_tokens: Some(150_000),
            post_tokens: Some(20_000),
        }),
        EventBody::Finding(Finding {
            kind: FindingKind::Secret,
            level: FindingLevel::Caution,
            text: "token in output".into(),
            detail: "random-token".into(),
            call_id: Some("toolu_1".into()),
        }),
    ]
}

fn kind_name(body: &EventBody) -> String {
    let value = serde_json::to_value(body).unwrap();
    value["kind"].as_str().unwrap().to_string()
}

#[test]
fn every_variant_round_trips() {
    let bodies = every_variant();
    assert_eq!(bodies.len(), 14, "one case per variant of Appendix A");
    for body in bodies {
        let original = event(body);
        let text = serde_json::to_string(&original).unwrap();
        let back: Event = serde_json::from_str(&text).unwrap();
        assert_eq!(back, original, "{text}");
    }
}

#[test]
fn kind_is_the_variant_name() {
    let names: Vec<String> = every_variant().iter().map(kind_name).collect();
    assert_eq!(
        names,
        [
            "UserPrompt",
            "AssistantText",
            "Thinking",
            "ToolCall",
            "ToolResult",
            "TodoUpdate",
            "BackgroundStart",
            "BackgroundEvent",
            "Usage",
            "CostState",
            "ContextInfo",
            "Notice",
            "Compaction",
            "Finding",
        ]
    );
}

#[test]
fn the_wire_form_is_flat() {
    let value = serde_json::to_value(event(EventBody::Notice(Notice {
        kind: "slash".into(),
        text: "/clear".into(),
    })))
    .unwrap();
    assert_eq!(
        value,
        json!({
            "turn": 3, "seq": 41, "ts": "2026-11-24T15:14:19.928Z", "sidechain": false,
            "uuid": "u-1", "kind": "Notice", "notice_kind": "slash", "text": "/clear"
        })
    );
}

#[test]
fn unknown_fields_are_ignored() {
    for body in every_variant() {
        let mut value: Value = serde_json::to_value(event(body.clone())).unwrap();
        value["added_by_a_newer_version"] = json!({"nested": [1, 2]});
        let back: Event = serde_json::from_value(value).unwrap();
        assert_eq!(back.body, body);
    }
}

#[test]
fn missing_fields_take_defaults() {
    let back: Event =
        serde_json::from_value(json!({"kind": "AssistantText", "text": "hi"})).unwrap();
    assert_eq!(back.turn, 0);
    assert_eq!(
        back.body,
        EventBody::AssistantText(AssistantText {
            text: "hi".into(),
            ..Default::default()
        })
    );
}

#[test]
fn session_meta_round_trips() {
    let meta = SessionMeta {
        session_id: Some("s".into()),
        project: Some("p".into()),
        cwd: Some("/p".into()),
        title: Some("t".into()),
        claude_version: Some("2.1.281".into()),
        started: Some("a".into()),
        last: Some("b".into()),
        turns: 4,
        git_branch: Some("main".into()),
    };
    let back: SessionMeta = serde_json::from_str(&serde_json::to_string(&meta).unwrap()).unwrap();
    assert_eq!(back, meta);
}
