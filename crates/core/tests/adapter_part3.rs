//! The Claude Code adapter: to-dos, background tasks, context, usage. Ported from the
//! reference's parser, cost, context and tasks tests.

mod common;

use ccboard_core::adapter::claude::ClaudeAdapter;
use ccboard_core::model::{BackgroundKind, ContextKind, Event, TodoSource};
use common::{feed_json, parse};
use serde_json::{Value, json};

fn feed_all(lines: Vec<Value>) -> (ClaudeAdapter, Vec<Event>) {
    let mut adapter = ClaudeAdapter::new();
    let events = lines
        .into_iter()
        .flat_map(|l| feed_json(&mut adapter, l))
        .collect();
    (adapter, events)
}

// ---- to-do lists ------------------------------------------------------------------

#[test]
fn task_tools_build_incremental_list() {
    let (_, events) = parse("tasks.jsonl");
    let updates = of!(events, TodoUpdate);
    let last = &updates.last().unwrap().items;
    let ids: Vec<&str> = last.iter().map(|i| i.id.as_deref().unwrap()).collect();
    assert_eq!(ids, ["1", "2", "3"]);
    let subjects: Vec<&str> = last.iter().map(|i| i.subject.as_str()).collect();
    assert_eq!(
        subjects,
        ["Run 'echo one'", "Run 'echo two'", "Run 'echo three'"]
    );
    assert!(last.iter().all(|i| i.status == "completed"));
    assert_eq!(last[0].active_form.as_deref(), Some("Running 'echo one'"));
    // the list grows on each create, then statuses move
    let sizes: Vec<usize> = updates[..3].iter().map(|u| u.items.len()).collect();
    assert_eq!(sizes, [1, 2, 3]);
    let statuses: Vec<&str> = updates[3].items.iter().map(|i| i.status.as_str()).collect();
    assert_eq!(statuses, ["in_progress", "pending", "pending"]);
    assert!(
        updates
            .iter()
            .all(|u| u.source == TodoSource::Tasks && !u.carried)
    );
}

#[test]
fn todowrite_replaces_whole_list() {
    let (_, events) = parse("todowrite.jsonl");
    let updates = of!(events, TodoUpdate);
    assert_eq!(updates.len(), 4);
    let first: Vec<&str> = updates[0].items.iter().map(|i| i.status.as_str()).collect();
    assert_eq!(first, ["in_progress", "pending", "pending"]);
    assert!(updates[3].items.iter().all(|i| i.status == "completed"));
    assert!(updates.iter().all(|u| u.source == TodoSource::TodoWrite));
}

#[test]
fn todowrite_data_works_without_the_call() {
    let (_, events) = parse("mixed.jsonl");
    let updates = of!(events, TodoUpdate);
    assert_eq!(updates.last().unwrap().items[0].subject, "Ship it");
}

#[test]
fn task_update_edits_and_deletes() {
    let call = |id: &str, tool: &str, input: Value| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": tool, "input": input}]}});
    let result = |id: &str, content: &str| json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": content}]}});
    let (_, events) = feed_all(vec![
        call(
            "c1",
            "TaskCreate",
            json!({"subject": "a", "metadata": {"priority": 2}}),
        ),
        result("c1", "Task #1 created successfully"),
        call(
            "c2",
            "TaskUpdate",
            json!({"taskId": "7", "status": "in_progress"}),
        ),
        result("c2", "Updated task #7"),
        call(
            "c3",
            "TaskUpdate",
            json!({"taskId": "1", "metadata": {"priority": null}}),
        ),
        result("c3", "Updated task #1"),
        call(
            "c4",
            "TaskUpdate",
            json!({"taskId": "7", "status": "deleted"}),
        ),
        result("c4", "Updated task #7"),
    ]);
    let updates = of!(events, TodoUpdate);
    assert_eq!(updates[0].items[0].priority, Some(2));
    let second: Vec<&str> = updates[1]
        .items
        .iter()
        .map(|i| i.subject.as_str())
        .collect();
    assert_eq!(
        second,
        ["a", "Task #7"],
        "an unknown id is added, sorted by id"
    );
    assert_eq!(
        updates[2].items[0].priority, None,
        "null removes the priority"
    );
    assert_eq!(updates[3].items.len(), 1);
}

#[test]
fn hook_carry_over_attachment_is_a_carried_todo_list() {
    let text = "Open to-dos carried over by ccboard from the previous session in this folder (ab8eb8cb, 2026-11-25). \
        Recreate them with TaskCreate (same subjects and priorities, in_progress ones as pending) before other work:\n\
        - [pending] Run 'echo two' (priority 1)\n- [in_progress] Run 'echo (three)'\n";
    let line = json!({
        "type": "attachment", "uuid": "a1", "timestamp": "2026-11-25T10:00:00.000Z",
        "attachment": {"type": "hook_success", "hookName": "SessionStart:clear", "hookEvent": "SessionStart",
                        "content": text, "stdout": format!("{text}\n"), "stderr": "", "exitCode": 0,
                        "command": "/x/ccboard hook", "durationMs": 171}
    });
    let (_, events) = feed_all(vec![line]);
    assert_eq!(events.len(), 1);
    let update = of!(events, TodoUpdate)[0];
    assert!(update.carried);
    let items: Vec<(&str, &str, Option<i64>)> = update
        .items
        .iter()
        .map(|i| (i.subject.as_str(), i.status.as_str(), i.priority))
        .collect();
    assert_eq!(
        items,
        [
            ("Run 'echo two'", "pending", Some(1)),
            ("Run 'echo (three)'", "in_progress", None)
        ]
    );
    let other = json!({"type": "attachment", "attachment": {"type": "hook_success",
        "hookName": "SessionStart:startup", "content": "some other hook", "exitCode": 0}});
    assert!(feed_all(vec![other]).1.is_empty());
}

// ---- usage and cost ---------------------------------------------------------------

#[test]
fn usage_is_counted_once_per_api_message() {
    let msg = |idx: u64, stop: &str| {
        json!({"type": "assistant", "timestamp": "2026-11-24T10:00:01.000Z", "apiBlockIndex": idx,
               "message": {"id": "m1", "model": "claude-opus-5-5", "stop_reason": stop,
                           "usage": {"input_tokens": 10, "output_tokens": 200,
                                     "cache_read_input_tokens": 50000, "cache_creation_input_tokens": 1000},
                           "content": [{"type": "text", "text": "hi"}]}})
    };
    let (_, events) = feed_all(vec![
        json!({"type": "user", "timestamp": "2026-11-24T10:00:00.000Z", "message": {"content": "do it"}}),
        msg(0, "tool_use"),
        msg(1, "tool_use"),
        json!({"type": "assistant", "isApiErrorMessage": true,
               "message": {"usage": {"output_tokens": 5}, "content": [{"type": "text", "text": "error"}]}}),
    ]);
    let usage = of!(events, Usage);
    assert_eq!(usage.len(), 1);
    assert_eq!(
        (usage[0].output, usage[0].cache_read, usage[0].cache_create),
        (200, 50_000, 1_000)
    );
    assert_eq!(usage[0].model, "claude-opus-5-5");
    let turns: Vec<u32> = events_of!(events, Usage).iter().map(|e| e.turn).collect();
    assert_eq!(turns, [1]);
}

// ---- context ------------------------------------------------------------------------

#[test]
fn context_events() {
    let att = |a: Value| json!({"type": "attachment", "timestamp": "2026-11-24T10:00:01.000Z", "attachment": a});
    let (_, events) = feed_all(vec![
        json!({"type": "permission-mode", "permissionMode": "auto", "sessionId": "s"}),
        json!({"type": "mode", "mode": "normal", "sessionId": "s"}),
        att(
            json!({"type": "model", "identity": {"modelId": "claude-opus-5-5", "marketingName": "Opus 5.5"}}),
        ),
        att(
            json!({"type": "mcp_instructions_delta", "addedNames": ["claude-in-chrome", "docs"], "removedNames": []}),
        ),
        att(json!({"type": "mcp_instructions_delta", "addedNames": [], "removedNames": ["docs"]})),
        att(
            json!({"type": "skill_listing", "names": ["a:b", "c"], "skillCount": 2, "content": "..."}),
        ),
        att(
            json!({"type": "instructions", "files": [{"path": "/x/CLAUDE.md", "type": "Project"}]}),
        ),
        json!({"type": "user", "timestamp": "2026-11-24T10:00:01.000Z", "message": {"content": "use the skill"}}),
        att(
            json!({"type": "invoked_skills", "skills": [{"name": "c", "path": "p", "content": "..."}]}),
        ),
        att(json!({"type": "agent_listing_delta", "addedTypes": ["Explore"], "removedTypes": []})),
        att(
            json!({"type": "environment", "snapshot": {"platform": "darwin", "shell": "zsh",
                                                        "isGitRepo": true, "scratchpadDirectory": "/tmp/x"}}),
        ),
        att(json!({"type": "date", "date": "2026-11-24"})),
    ]);
    let infos = of!(events, ContextInfo);
    let has = |kind: ContextKind, items: &[&str], removed: &[&str]| {
        infos
            .iter()
            .any(|i| i.kind == kind && i.items == items && i.removed == removed)
    };
    assert!(has(ContextKind::Permission, &["auto"], &[]));
    assert!(has(ContextKind::Mode, &["normal"], &[]));
    assert!(has(ContextKind::Model, &["Opus 5.5"], &[]));
    assert!(has(ContextKind::Mcp, &["claude-in-chrome", "docs"], &[]));
    assert!(has(ContextKind::Mcp, &[], &["docs"]));
    assert!(has(ContextKind::Skills, &["a:b", "c"], &[]));
    assert!(has(
        ContextKind::Instructions,
        &["/x/CLAUDE.md (Project)"],
        &[]
    ));
    assert!(has(ContextKind::SkillUsed, &["c"], &[]));
    assert!(has(ContextKind::Agents, &["Explore"], &[]));
    let env = infos
        .iter()
        .find(|i| i.kind == ContextKind::Environment)
        .unwrap();
    assert!(env.items.contains(&"platform: darwin".to_string()));
    assert!(!env.items.iter().any(|i| i.contains("scratch")));
    assert_eq!(
        infos.len(),
        10,
        "a date attachment says nothing about context"
    );
}

// ---- background tasks ---------------------------------------------------------------

fn ts(s: u32) -> String {
    format!("2026-11-24T10:00:{s:02}.000Z")
}

fn call(id: &str, tool: &str, input: Value, t: u32) -> Value {
    json!({"type": "assistant", "timestamp": ts(t),
           "message": {"content": [{"type": "tool_use", "id": id, "name": tool, "input": input}]}})
}

fn result(id: &str, content: &str, data: Value, t: u32) -> Value {
    json!({"type": "user", "timestamp": ts(t),
           "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": content, "is_error": false}]},
           "toolUseResult": data})
}

fn notice(
    task: &str,
    t: u32,
    status: Option<&str>,
    summary: &str,
    event: Option<&str>,
    out: Option<&str>,
) -> Value {
    let mut body = format!("<task-id>{task}</task-id>");
    if let Some(out) = out {
        body += &format!("<output-file>{out}</output-file>");
    }
    if let Some(status) = status {
        body += &format!("<status>{status}</status>");
    }
    body += &format!("<summary>{summary}</summary>");
    if let Some(event) = event {
        body += &format!("<event>{event}</event>");
    }
    json!({"type": "user", "timestamp": ts(t),
           "message": {"content": format!("<task-notification>{body}</task-notification>")}})
}

#[test]
fn background_events() {
    let (_, events) = feed_all(vec![
        json!({"type": "user", "timestamp": ts(0), "message": {"content": "build it"}}),
        call(
            "t1",
            "Bash",
            json!({"command": "make all\nmake test", "description": "Build everything", "run_in_background": true}),
            1,
        ),
        result(
            "t1",
            "Command running in background with ID: bg1. Output is being written to: /tmp/bg1.output. You will be notified.",
            json!({"stdout": "", "stderr": "", "interrupted": false, "backgroundTaskId": "bg1"}),
            1,
        ),
        call(
            "t2",
            "Bash",
            json!({"command": "pytest", "description": "Long tests"}),
            2,
        ),
        result(
            "t2",
            "Command did not complete within its 120s timeout and was moved to the background (ID: bg2). Output is being written to: /nowhere/bg2.output. You will",
            json!({"stdout": "", "backgroundTaskId": "bg2", "timedOutAfterMs": 120000}),
            4,
        ),
        call(
            "t3",
            "Monitor",
            json!({"command": "tail -f log", "description": "watch build", "timeout_ms": 1000}),
            5,
        ),
        result(
            "t3",
            "Monitor started",
            json!({"taskId": "mon1", "timeoutMs": 1000, "persistent": false}),
            5,
        ),
        notice("mon1", 6, None, "", Some("- 10 files built"), None),
        notice("mon1", 7, None, "", Some("- 20 files built"), None),
        notice(
            "bg2",
            9,
            Some("failed"),
            "Background command \"Long tests\" failed (exit code 1)",
            None,
            Some("/nowhere/bg2.output"),
        ),
        call("t4", "TaskStop", json!({"task_id": "bg1"}), 10),
        result("t4", "stopped", json!({}), 10),
    ]);
    let starts = of!(events, BackgroundStart);
    let summary: Vec<(&str, BackgroundKind, bool)> = starts
        .iter()
        .map(|s| (s.task_id.as_str(), s.kind, s.moved))
        .collect();
    assert_eq!(
        summary,
        [
            ("bg1", BackgroundKind::Bash, false),
            ("bg2", BackgroundKind::Bash, true),
            ("mon1", BackgroundKind::Monitor, false)
        ]
    );
    assert_eq!(
        starts[0].output_path.as_deref(),
        Some(std::path::Path::new("/tmp/bg1.output"))
    );
    assert_eq!(starts[0].label, "Build everything");
    assert_eq!(starts[0].started.as_deref(), Some(ts(1).as_str()));
    assert_eq!(starts[2].label, "watch build");
    let news = of!(events, BackgroundEvent);
    let summary: Vec<(&str, Option<&str>, Option<i32>)> = news
        .iter()
        .map(|e| (e.task_id.as_str(), e.status.as_deref(), e.exit_code))
        .collect();
    assert_eq!(
        summary,
        [
            ("mon1", None, None),
            ("mon1", None, None),
            ("bg2", Some("failed"), Some(1)),
            ("bg1", Some("stopped"), None)
        ]
    );
    assert_eq!(news[1].event, "- 20 files built");
    assert_eq!(
        news[2].output_path.as_deref(),
        Some(std::path::Path::new("/nowhere/bg2.output"))
    );
}

#[test]
fn a_background_agent_is_a_background_task_keyed_by_its_call() {
    // review LEAD-1: a background Agent got its launch result at once, so it showed as done
    // while it ran, and its <task-notification> (with a <tool-use-id>) matched no task.
    // Real logs write run_in_background as the string "true" (owner's survey, 2026-12-03),
    // and newer Claude Code launches agents in the background without it at all: the
    // launch result's text is the sign (owner's note 4, 2026-12-05).
    let agent = |id: &str, flag: Value, t: u32| {
        let mut input = json!({"description": format!("agent {id}"),
                               "subagent_type": "general-purpose", "prompt": "do it"});
        if !flag.is_null() {
            input["run_in_background"] = flag;
        }
        call(id, "Agent", input, t)
    };
    let launched = |id: &str, is_error: bool, t: u32| {
        json!({"type": "user", "timestamp": ts(t), "message": {"content": [{"type": "tool_result",
               "tool_use_id": id, "is_error": is_error,
               "content": [{"type": "text", "text": "Async agent launched successfully."}]}]}})
    };
    let note = |agent: &str, id: &str, status: &str, t: u32| {
        json!({"type": "user", "timestamp": ts(t), "origin": {"kind": "task-notification"},
               "message": {"content": format!(
                   "<task-notification>\n<task-id>{agent}</task-id>\n<tool-use-id>{id}</tool-use-id>\n\
                    <status>{status}</status>\n<summary>Agent done</summary>\n</task-notification>")}})
    };
    let (_, events) = feed_all(vec![
        json!({"type": "user", "timestamp": ts(0), "message": {"content": "go"}}),
        agent("a_str", json!("true"), 1),
        launched("a_str", false, 1),
        agent("a_bool", json!(true), 2),
        launched("a_bool", false, 2),
        // a foreground agent: its result is its report, not a launch
        agent("a_false", json!("false"), 3),
        json!({"type": "user", "timestamp": ts(3), "message": {"content": [{"type": "tool_result",
               "tool_use_id": "a_false", "content": [{"type": "text", "text": "Two bugs found."}]}]}}),
        agent("a_err", json!("true"), 4),
        launched("a_err", true, 4),
        // no flag: launched in the background all the same (owner's note 4), known by
        // its text, or by `toolUseResult.isAsync` whatever the text says
        agent("a_none", Value::Null, 5),
        launched("a_none", false, 5),
        agent("a_async", Value::Null, 6),
        json!({"type": "user", "timestamp": ts(6), "toolUseResult": {"isAsync": true, "status": "async_launched"},
               "message": {"content": [{"type": "tool_result", "tool_use_id": "a_async",
               "content": [{"type": "text", "text": "Working on it."}]}]}}),
        note("x1", "a_str", "completed", 9),
        note("x2", "a_bool", "failed", 10),
        note("x3", "a_none", "completed", 11),
    ]);
    let wire: Vec<Value> = events
        .iter()
        .map(|e| serde_json::to_value(&e.body).unwrap())
        .collect();
    let starts: Vec<(String, String, String)> = wire
        .iter()
        .filter(|b| b["kind"] == "BackgroundStart")
        .map(|b| {
            let s = |k: &str| b[k].as_str().unwrap_or_default().to_string();
            (s("task_id"), s("background_kind"), s("label"))
        })
        .collect();
    assert_eq!(
        starts,
        [
            ("a_str".into(), "Agent".into(), "agent a_str".into()),
            ("a_bool".into(), "Agent".into(), "agent a_bool".into()),
            ("a_none".into(), "Agent".into(), "agent a_none".into()),
            ("a_async".into(), "Agent".into(), "agent a_async".into()),
        ],
        "only launched background agents start a task"
    );
    let ends: Vec<(String, String)> = wire
        .iter()
        .filter(|b| b["kind"] == "BackgroundEvent")
        .map(|b| {
            let s = |k: &str| b[k].as_str().unwrap_or_default().to_string();
            (s("tool_use_id"), s("status"))
        })
        .collect();
    assert_eq!(
        ends,
        [
            ("a_str".into(), "completed".into()),
            ("a_bool".into(), "failed".into()),
            ("a_none".into(), "completed".into())
        ],
        "each notification names the call it ends"
    );
}
