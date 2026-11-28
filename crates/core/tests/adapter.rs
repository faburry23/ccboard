//! The Claude Code adapter, ported from the reference's parser tests.

mod common;

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
use common::{feed_json, parse};
use serde_json::json;

// ---- real fixtures: an SDK session ------------------------------------------------

#[test]
fn sdk_prompt_without_origin_is_a_prompt() {
    let (adapter, events) = parse("tasks.jsonl");
    let prompts = of!(events, UserPrompt);
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].text.starts_with("Use your task tool"));
    assert_eq!(adapter.meta().turns, 1);
    assert_eq!(adapter.meta().claude_version.as_deref(), Some("2.1.281"));
}

#[test]
fn progress_notes_vs_final_answer_in_real_session() {
    let (_, events) = parse("tasks.jsonl");
    let texts = of!(events, AssistantText);
    assert_eq!(
        texts.iter().map(|t| t.r#final).collect::<Vec<_>>(),
        [false, true]
    );
    assert!(texts[0].text.starts_with("I've finished 1 of 3"));
}

// ---- mixed fixture ----------------------------------------------------------------

#[test]
fn meta() {
    let (adapter, _) = parse("mixed.jsonl");
    let m = adapter.meta();
    assert_eq!(
        m.session_id.as_deref(),
        Some("11111111-2222-4333-8444-555555555555")
    );
    assert_eq!(m.cwd.as_deref(), Some("/Users/dev/demo"));
    assert_eq!(m.project.as_deref(), Some("demo"));
    assert_eq!(m.title.as_deref(), Some("Fix greeting"));
    assert_eq!(m.started.as_deref(), Some("2026-11-24T10:00:01.000Z"));
    assert_eq!(m.git_branch.as_deref(), Some("main"));
}

#[test]
fn prompts_exclude_meta_and_commands() {
    let (_, events) = parse("mixed.jsonl");
    let prompts = of!(events, UserPrompt);
    let texts: Vec<&str> = prompts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Fix the greeting and run the tests",
            "What does this screenshot show?",
            "also update the README",
        ]
    );
    assert_eq!(prompts[1].images, 1);
    assert_eq!(
        prompts.iter().map(|p| p.queued).collect::<Vec<_>>(),
        [false, false, true]
    );
}

#[test]
fn turns_are_numbered_from_one_at_each_prompt() {
    let (_, events) = parse("mixed.jsonl");
    let turns: Vec<u32> = events_of!(events, UserPrompt)
        .iter()
        .map(|e| e.turn)
        .collect();
    assert_eq!(turns, [1, 2, 3]);
    assert!(events.iter().all(|e| e.turn <= 3));
    let seqs: Vec<u64> = events.iter().map(|e| e.seq).collect();
    assert!(seqs.windows(2).all(|w| w[0] <= w[1]), "seq follows the log");
}

fn notices(events: &[ccboard_core::model::Event]) -> Vec<(String, String)> {
    of!(events, Notice)
        .iter()
        .map(|n| (n.kind.clone(), n.text.clone()))
        .collect()
}

#[test]
fn queued_task_notification_attachment() {
    let (_, events) = parse("mixed.jsonl");
    let expected = (
        "task_notification".to_string(),
        "Background command \"make\" completed (exit code 0)".to_string(),
    );
    assert!(notices(&events).contains(&expected));
}

#[test]
fn assistant_blocks_split_across_lines() {
    let (_, events) = parse("mixed.jsonl");
    let thinking: Vec<&str> = of!(events, Thinking)
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(
        thinking,
        ["Need to look at hello.py first."],
        "empty one dropped"
    );
    let texts = of!(events, AssistantText);
    assert_eq!(texts[0].text, "Let me fix the greeting.");
    assert!(!texts[0].r#final);
    assert_eq!(texts[1].text, "Done: greeting fixed, tests pass.");
    assert!(texts[1].r#final);
    let last = texts.last().unwrap();
    assert!(last.is_error && last.text.contains("Login expired"));
}

#[test]
fn tool_calls() {
    let (_, events) = parse("mixed.jsonl");
    let calls = of!(events, ToolCall);
    let call = |id: &str| *calls.iter().find(|c| c.id == id).unwrap();
    assert_eq!(call("toolu_edit1").name, "Edit");
    assert_eq!(call("toolu_edit1").input["new_string"], "print('hello')\n");
    assert!(
        call("toolu_write1").input["file_path"]
            .as_str()
            .unwrap()
            .ends_with("test_hello.py")
    );
    assert_eq!(
        call("toolu_bash_ok").input["command"],
        "python -m pytest -q"
    );
    assert_eq!(call("toolu_bash_ok").summary, "$ python -m pytest -q");
    assert_eq!(call("toolu_bash_ok").caller.as_deref(), Some("direct"));
}

#[test]
fn notices_are_kept() {
    let (_, events) = parse("mixed.jsonl");
    let all = notices(&events);
    let has = |k: &str, t: &str| all.contains(&(k.to_string(), t.to_string()));
    assert!(has("command", "/model opus"));
    assert!(has("command_output", "Set model to Opus"));
    assert!(has(
        "task_notification",
        "Background command \"sleep 1\" completed (exit code 0)"
    ));
    assert!(has("interrupt", "Request interrupted by user"));
    assert!(all.iter().any(|(k, _)| k == "compact_summary"));
    assert!(
        !all.iter()
            .any(|(_, t)| t.contains("Caveat") || t.contains("Skill body"))
    );
}

#[test]
fn turn_duration_is_a_notice() {
    let (_, events) = parse("mixed.jsonl");
    assert!(notices(&events).contains(&("turn_duration".into(), "10500".into())));
}

#[test]
fn compaction() {
    let (_, events) = parse("mixed.jsonl");
    let compactions = of!(events, Compaction);
    assert_eq!(compactions.len(), 1);
    let c = compactions[0];
    assert_eq!(c.trigger.as_deref(), Some("auto"));
    assert_eq!((c.pre_tokens, c.post_tokens), (Some(967_897), Some(20_822)));
}

#[test]
fn sidechain_call_is_labelled_not_dropped() {
    let (_, events) = parse("mixed.jsonl");
    let side = events
        .iter()
        .find(|e| matches!(&e.body, ccboard_core::model::EventBody::ToolCall(c) if c.id == "toolu_side"))
        .unwrap();
    assert!(side.sidechain);
}

#[test]
fn garbage_and_unknown_lines_are_ignored() {
    let mut adapter = ClaudeAdapter::new();
    for line in [
        &b""[..],
        b"\n",
        b"{broken",
        b"[1,2]",
        b"\"str\"",
        br#"{"type":"from-the-future","x":{}}"#,
        br#"{"type":"assistant"}"#,
        br#"{"type":"user","message":{"content":[{"type":"weird"}]}}"#,
        br#"{"type":"assistant","message":{"content":[1, null, {"type":"tool_use"}]}}"#,
        br#"{"type":"user","message":["x"]}"#,
    ] {
        assert!(
            adapter.feed(line).is_empty(),
            "{}",
            String::from_utf8_lossy(line)
        );
    }
}

#[test]
fn slash_command_logged_as_system_local_command() {
    let mut adapter = ClaudeAdapter::new();
    let events = feed_json(
        &mut adapter,
        json!({"type": "system", "subtype": "local_command",
               "content": "<local-command-stdout>Login successful</local-command-stdout>"}),
    );
    assert_eq!(
        notices(&events),
        [("command_output".into(), "Login successful".into())]
    );
}

#[test]
fn cost_state_line() {
    let mut adapter = ClaudeAdapter::new();
    let events = feed_json(
        &mut adapter,
        json!({"type": "cost-state", "totalCostUSD": 4.21, "totalAPIDuration": 1000,
               "totalDuration": 5000, "totalLinesAdded": 12, "totalLinesRemoved": 3,
               "modelUsage": {"claude-opus-5-5": {"inputTokens": 10}}}),
    );
    let cost = of!(events, CostState);
    assert_eq!(cost.len(), 1);
    assert_eq!(cost[0].total_usd, 4.21);
    assert_eq!((cost[0].api_ms, cost[0].wall_ms), (1000, 5000));
    assert_eq!((cost[0].lines_added, cost[0].lines_removed), (12, 3));
    assert!(cost[0].model_usage.contains_key("claude-opus-5-5"));
}

#[test]
fn custom_title_wins_over_ai_title() {
    let mut adapter = ClaudeAdapter::new();
    feed_json(
        &mut adapter,
        json!({"type": "ai-title", "aiTitle": "first"}),
    );
    assert_eq!(adapter.meta().title.as_deref(), Some("first"));
    feed_json(
        &mut adapter,
        json!({"type": "custom-title", "customTitle": "mine"}),
    );
    feed_json(
        &mut adapter,
        json!({"type": "ai-title", "aiTitle": "later"}),
    );
    assert_eq!(adapter.meta().title.as_deref(), Some("mine"));
}

// ---- drift detection ----------------------------------------------------------------

#[test]
fn unknown_shapes_are_counted_by_kind() {
    let mut adapter = ClaudeAdapter::new();
    feed_json(
        &mut adapter,
        json!({"type": "assistant", "message": {"content": [{"type": "hologram"}, {"type": "text", "text": "hi"}]}}),
    );
    feed_json(
        &mut adapter,
        json!({"type": "telepathy", "message": {"content": "?"}}),
    );
    feed_json(
        &mut adapter,
        json!({"type": "queue-operation", "operation": "enqueue"}),
    );
    adapter.feed(b"{not json");
    adapter.feed(b"\n");
    let s = adapter.skipped();
    assert_eq!(s.get("block:hologram"), 1);
    assert_eq!(s.get("line:telepathy"), 1);
    assert_eq!(s.get("bad-json"), 1);
    assert_eq!(s.total(), 3, "known noise and blank lines are not drift");
    assert!(s.summary(4).starts_with("3 unknown shapes in this log ("));
    assert_eq!(ClaudeAdapter::new().skipped().summary(4), "");
}

#[test]
fn fixtures_have_no_unknown_shapes() {
    for name in [
        "tasks.jsonl",
        "todowrite.jsonl",
        "questions.jsonl",
        "interrupted.jsonl",
    ] {
        let (adapter, _) = parse(name);
        assert!(
            adapter.skipped().is_empty(),
            "{name}: {:?}",
            adapter.skipped()
        );
    }
    let (adapter, _) = parse("mixed.jsonl"); // malformed lines on purpose
    assert_eq!(adapter.skipped().get("bad-json"), 2);
}
