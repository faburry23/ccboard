//! Opt-in: parse every local Claude Code log and fail on any unknown shape.
//!
//! `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`
//!
//! The logs are private: this prints counts only, never log content. Panic messages
//! are silenced because they can quote the text being parsed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
use ccboard_core::adapter::shape;
use ccboard_core::model::EventBody;

fn claude_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".claude"))
}

/// Every `projects/*/*.jsonl` under the Claude Code folder.
fn session_logs(root: &Path) -> Vec<PathBuf> {
    let mut logs = Vec::new();
    let Ok(projects) = std::fs::read_dir(root.join("projects")) else {
        return logs;
    };
    for project in projects.flatten() {
        let Ok(files) = std::fs::read_dir(project.path()) else {
            continue;
        };
        let jsonl = files.flatten().map(|f| f.path());
        logs.extend(jsonl.filter(|p| p.extension().is_some_and(|e| e == "jsonl")));
    }
    logs.sort();
    logs
}

#[derive(Default)]
struct Counts {
    lines: u64,
    events: u64,
    calls: u64,
    results: u64,
}

fn parse(path: &Path, counts: &mut Counts) -> Option<ClaudeAdapter> {
    let bytes = std::fs::read(path).ok()?;
    let mut adapter = ClaudeAdapter::new();
    for line in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        counts.lines += 1;
        for event in adapter.feed(line) {
            counts.events += 1;
            counts.calls += u64::from(matches!(event.body, EventBody::ToolCall(_)));
            counts.results += u64::from(matches!(event.body, EventBody::ToolResult(_)));
        }
    }
    Some(adapter)
}

#[test]
fn every_local_log_parses_without_unknown_shapes() {
    if std::env::var_os("CCBOARD_REAL_LOGS").is_none() {
        println!("skipped: set CCBOARD_REAL_LOGS=1 to parse every local log");
        return;
    }
    std::panic::set_hook(Box::new(|_| {}));
    let root = claude_dir().expect("no home folder");
    let logs = session_logs(&root);
    assert!(!logs.is_empty(), "no local logs found");
    let mut failures = Vec::new();
    let mut totals = Counts::default();
    for path in &logs {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut counts = Counts::default();
        let Some(adapter) = parse(path, &mut counts) else {
            failures.push(format!("{name}: unreadable"));
            continue;
        };
        let skipped = adapter.skipped().most_common();
        if !skipped.is_empty() {
            failures.push(format!("{name}: skipped {skipped:?}"));
            // phase 9.5a: the shapes, keys and JSON types only, for docs/LOG_FORMAT.md
            for (kind, shapes) in adapter.skipped().shapes() {
                for shape in shapes {
                    assert!(only_keys_and_types(&shape), "a value in a shape: {kind}");
                    println!("  shape {kind}: {shape}");
                }
            }
        }
        if counts.results > counts.calls {
            failures.push(format!(
                "{name}: {} results for {} calls",
                counts.results, counts.calls
            ));
        }
        totals.lines += counts.lines;
        totals.events += counts.events;
        totals.calls += counts.calls;
        totals.results += counts.results;
    }
    println!(
        "{} logs, {} lines, {} events, {} calls, {} results, {} with problems",
        logs.len(),
        totals.lines,
        totals.events,
        totals.calls,
        totals.results,
        failures.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What the review's phase 5 asks the owner (docs/archive/2026-12-02-phases.md): tag names,
/// key shapes and counts only, never a value. Printed with `--nocapture`.
#[derive(Default)]
struct Survey {
    /// ADP-2: the structural tag a user text block starts with, by name.
    user_tags: BTreeMap<String, u64>,
    /// LEAD-1: Agent (or Task) calls with `run_in_background` true (the JSON bool or the
    /// string "true", which real logs write), and their ids.
    agent_bg_calls: u64,
    /// Owner's note 4: Agent (or Task) results that say "Async agent launched" whose call
    /// had no such flag (counted, never shown).
    agent_launches_without_flag: u64,
    agent_bg_ids: BTreeSet<String>,
    /// Agent (or Task) calls without the flag, to count their launches.
    agent_plain_ids: BTreeSet<String>,
    /// The shapes of those calls' tool_result blocks and of the lines holding them.
    agent_bg_result_shapes: BTreeSet<String>,
    agent_bg_result_line_shapes: BTreeSet<String>,
    /// Tags inside the result text of those calls.
    agent_bg_result_tags: BTreeMap<String, u64>,
    /// `<task-notification>` user blocks: how many, the tags inside, the line shapes,
    /// and how many name an Agent's tool-use id (as `<tool-use-id>` or as `<task-id>`).
    notifications: u64,
    notification_tags: BTreeMap<String, u64>,
    notification_line_shapes: BTreeSet<String>,
    notifications_with_agent_tool_use_id: u64,
    notifications_with_agent_task_id: u64,
    /// Backwards from the notifications: the ids their `<tool-use-id>` and `<task-id>`
    /// name (gathered in a first pass over the log), the tool name and shape of the calls
    /// with those ids, and the shapes and tags of those calls' results.
    notified_ids: BTreeSet<String>,
    notified_tools: BTreeMap<String, u64>,
    notified_call_shapes: BTreeSet<String>,
    notified_result_shapes: BTreeSet<String>,
    /// The lines holding those results: their `toolUseResult` keys (owner's note 4).
    notified_result_line_shapes: BTreeSet<String>,
    notified_result_tags: BTreeMap<String, u64>,
    /// ADP-3: `file-history-snapshot` lines, their shapes, and the logs they end.
    snapshot_lines: u64,
    snapshot_shapes: BTreeSet<String>,
    logs_ending_in_a_snapshot: u64,
    logs_ending_otherwise: u64,
}

fn is_tag_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The `<name>` a text starts with, when it is a structural tag.
fn tag_name_at(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix('<')?;
    let name = &rest[..rest.find('>')?];
    is_tag_name(name).then_some(name)
}

/// Every structural `<name>` inside a text, each once.
fn tag_names_in(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (i, _) in text.match_indices('<') {
        let rest = &text[i + 1..];
        if let Some(end) = rest.find('>') {
            let name = &rest[..end];
            if is_tag_name(name) {
                names.insert(name.to_string());
            }
        }
    }
    names
}

/// The text inside `<name>…</name>`, when both tags are there.
fn inside<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&format!("</{name}>"))?;
    Some(text[start..start + end].trim())
}

/// A content's text blocks: a string, or the `text` of each `text` block.
fn texts_of(content: &serde_json::Value) -> Vec<&str> {
    match content {
        serde_json::Value::String(s) => vec![s.as_str()],
        serde_json::Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
            .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
            .collect(),
        _ => Vec::new(),
    }
}

fn add_shape(set: &mut BTreeSet<String>, v: &serde_json::Value) {
    if set.len() < 5 {
        set.insert(shape(v));
    }
}

fn bump(map: &mut BTreeMap<String, u64>, name: &str) {
    *map.entry(name.to_string()).or_default() += 1;
}

fn survey_line(v: &serde_json::Value, s: &mut Survey) {
    let kind = v.get("type").and_then(|t| t.as_str()).unwrap_or_default();
    if kind == "file-history-snapshot" {
        s.snapshot_lines += 1;
        add_shape(&mut s.snapshot_shapes, v);
        return;
    }
    let Some(content) = v.pointer("/message/content") else {
        return;
    };
    if kind == "assistant" {
        for block in content.as_array().into_iter().flatten() {
            let name = block
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or_default();
            let background = match block.pointer("/input/run_in_background") {
                Some(serde_json::Value::Bool(b)) => *b,
                Some(serde_json::Value::String(t)) => t.trim().eq_ignore_ascii_case("true"),
                _ => false,
            };
            let id = block.get("id").and_then(|i| i.as_str()).unwrap_or_default();
            if matches!(name, "Agent" | "Task") {
                if background {
                    s.agent_bg_calls += 1;
                    s.agent_bg_ids.insert(id.to_string());
                } else {
                    s.agent_plain_ids.insert(id.to_string());
                }
            }
            if s.notified_ids.contains(id) {
                // a tool's name is a fixed vocabulary (LOG_FORMAT.md lists them), not a value
                let name = if is_tool_name(name) { name } else { "?" };
                bump_any(&mut s.notified_tools, name);
                add_shape(&mut s.notified_call_shapes, block);
            }
        }
    }
    if kind != "user" {
        return;
    }
    for block in content.as_array().into_iter().flatten() {
        if block.get("type").and_then(|t| t.as_str()) != Some("tool_result") {
            continue;
        }
        let id = block
            .get("tool_use_id")
            .and_then(|i| i.as_str())
            .unwrap_or_default();
        if s.agent_bg_ids.contains(id) {
            add_shape(&mut s.agent_bg_result_shapes, block);
            add_shape(&mut s.agent_bg_result_line_shapes, v);
            for text in block.get("content").map(texts_of).unwrap_or_default() {
                for tag in tag_names_in(text) {
                    bump(&mut s.agent_bg_result_tags, &tag);
                }
            }
        }
        if s.agent_plain_ids.contains(id)
            && block
                .get("content")
                .map(texts_of)
                .unwrap_or_default()
                .iter()
                .any(|t| t.trim_start().starts_with("Async agent launched"))
        {
            s.agent_launches_without_flag += 1;
        }
        if s.notified_ids.contains(id) {
            add_shape(&mut s.notified_result_shapes, block);
            add_shape(&mut s.notified_result_line_shapes, v);
            for text in block.get("content").map(texts_of).unwrap_or_default() {
                for tag in tag_names_in(text) {
                    bump(&mut s.notified_result_tags, &tag);
                }
            }
        }
    }
    for text in texts_of(content) {
        let Some(tag) = tag_name_at(text) else {
            continue;
        };
        bump(&mut s.user_tags, tag);
        if tag != "task-notification" {
            continue;
        }
        s.notifications += 1;
        add_shape(&mut s.notification_line_shapes, v);
        for name in tag_names_in(text) {
            bump(&mut s.notification_tags, &name);
        }
        let names_an_agent =
            |field: &str| inside(text, field).is_some_and(|id| s.agent_bg_ids.contains(id));
        s.notifications_with_agent_tool_use_id += u64::from(names_an_agent("tool-use-id"));
        s.notifications_with_agent_task_id += u64::from(names_an_agent("task-id"));
    }
}

/// The ids a log's notifications name, for the pass that looks at their calls.
fn notified_ids_in(lines: &[serde_json::Value], ids: &mut BTreeSet<String>) {
    for v in lines {
        if v.get("type").and_then(|t| t.as_str()) != Some("user") {
            continue;
        }
        let Some(content) = v.pointer("/message/content") else {
            continue;
        };
        for text in texts_of(content) {
            if tag_name_at(text) != Some("task-notification") {
                continue;
            }
            for field in ["tool-use-id", "task-id"] {
                if let Some(id) = inside(text, field).filter(|id| !id.is_empty()) {
                    ids.insert(id.to_string());
                }
            }
        }
    }
}

fn is_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn bump_any(map: &mut BTreeMap<String, u64>, name: &str) {
    *map.entry(name.to_string()).or_default() += 1;
}

fn print_counts(title: &str, map: &BTreeMap<String, u64>) {
    println!("{title}:");
    for (name, n) in map {
        assert!(is_tag_name(name));
        println!("  <{name}> ×{n}");
    }
}

fn print_tool_counts(title: &str, map: &BTreeMap<String, u64>) {
    println!("{title}:");
    for (name, n) in map {
        assert!(name == "?" || is_tool_name(name));
        println!("  {name} ×{n}");
    }
}

fn print_shapes(title: &str, set: &BTreeSet<String>) {
    println!("{title}:");
    for shape in set {
        assert!(only_keys_and_types(shape), "a value in a shape");
        println!("  {shape}");
    }
}

#[test]
fn the_shapes_phase_5_asks_about() {
    if std::env::var_os("CCBOARD_REAL_LOGS").is_none() {
        println!("skipped: set CCBOARD_REAL_LOGS=1 to survey every local log");
        return;
    }
    std::panic::set_hook(Box::new(|_| {}));
    let root = claude_dir().expect("no home folder");
    let logs = session_logs(&root);
    assert!(!logs.is_empty(), "no local logs found");
    let mut s = Survey::default();
    for path in &logs {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let lines: Vec<serde_json::Value> = bytes
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .filter_map(|l| serde_json::from_slice(l).ok())
            .collect();
        // first pass: the ids the notifications name; second: every line, calls included
        notified_ids_in(&lines, &mut s.notified_ids);
        for v in &lines {
            survey_line(v, &mut s);
        }
        let last_kind = lines
            .last()
            .and_then(|v| v.get("type"))
            .and_then(|t| t.as_str())
            .unwrap_or_default();
        if last_kind == "file-history-snapshot" {
            s.logs_ending_in_a_snapshot += 1;
        } else {
            s.logs_ending_otherwise += 1;
        }
    }
    println!("== ADP-2: tags user text blocks start with ==");
    print_counts("user text tags", &s.user_tags);
    println!("== LEAD-1: background Agent launches ==");
    println!(
        "Agent/Task calls with run_in_background true (bool or \"true\"): {} ({} ids)",
        s.agent_bg_calls,
        s.agent_bg_ids.len()
    );
    println!(
        "Agent/Task launches in the background without the flag (note 4): {}",
        s.agent_launches_without_flag
    );
    print_shapes("their tool_result blocks", &s.agent_bg_result_shapes);
    print_shapes(
        "the lines holding those results",
        &s.agent_bg_result_line_shapes,
    );
    print_counts("tags inside those results' text", &s.agent_bg_result_tags);
    println!("task-notification blocks: {}", s.notifications);
    print_counts("tags inside task-notification blocks", &s.notification_tags);
    print_shapes(
        "the lines holding task-notifications",
        &s.notification_line_shapes,
    );
    println!(
        "notifications whose <tool-use-id> is a background Agent's id: {}; whose <task-id> is: {}",
        s.notifications_with_agent_tool_use_id, s.notifications_with_agent_task_id
    );
    println!("== LEAD-1, backwards: the calls the notifications name ==");
    println!(
        "distinct ids named by <tool-use-id> or <task-id>: {}",
        s.notified_ids.len()
    );
    print_tool_counts("tools of the calls with those ids", &s.notified_tools);
    print_shapes("those calls (tool_use blocks)", &s.notified_call_shapes);
    print_shapes("their tool_result blocks", &s.notified_result_shapes);
    print_shapes(
        "the lines holding them (toolUseResult keys)",
        &s.notified_result_line_shapes,
    );
    print_counts("tags inside those results' text", &s.notified_result_tags);
    println!("== ADP-3: file-history-snapshot lines ==");
    println!(
        "snapshot lines: {}; logs ending in one: {}; logs ending otherwise: {}",
        s.snapshot_lines, s.logs_ending_in_a_snapshot, s.logs_ending_otherwise
    );
    print_shapes("snapshot line shapes", &s.snapshot_shapes);
}

#[test]
fn the_survey_prints_names_and_shapes_only() {
    assert_eq!(
        tag_name_at("  <bash-input>ls</bash-input>"),
        Some("bash-input")
    );
    assert_eq!(tag_name_at("<Not A Tag>"), None);
    assert_eq!(tag_name_at("hello <b>x</b>"), None);
    let names = tag_names_in(
        "<task-notification><task-id>t1</task-id><status>ok</status></task-notification>",
    );
    assert_eq!(
        names.into_iter().collect::<Vec<_>>(),
        ["status", "task-id", "task-notification"]
    );
    assert_eq!(inside("<a><task-id> t1 </task-id>", "task-id"), Some("t1"));
    let mut s = Survey::default();
    let call = serde_json::json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": "toolu_1", "name": "Agent", "input": {"run_in_background": true}}]}});
    let result = serde_json::json!({"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": "toolu_1", "content": "Async agent launched"}]}});
    let note = serde_json::json!({"type": "user", "message": {"content": [{"type": "text",
        "text": "<task-notification><tool-use-id>toolu_1</tool-use-id><status>completed</status></task-notification>"}]}});
    let snapshot =
        serde_json::json!({"type": "file-history-snapshot", "snapshot": {"timestamp": "x"}});
    // owner's note 4: the flag as a string, and a launch without it
    let call2 = serde_json::json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": "toolu_2", "name": "Agent", "input": {"run_in_background": "true"}},
        {"type": "tool_use", "id": "toolu_3", "name": "Agent", "input": {}}]}});
    let result3 = serde_json::json!({"type": "user", "toolUseResult": {"status": "async_launched"},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "toolu_3",
        "content": [{"type": "text", "text": "Async agent launched successfully."}]}]}});
    let lines = [call, call2, result, result3, note, snapshot];
    notified_ids_in(&lines, &mut s.notified_ids);
    for v in &lines {
        survey_line(v, &mut s);
    }
    assert_eq!(s.agent_bg_calls, 2, "the bool and the string");
    assert_eq!(s.agent_launches_without_flag, 1);
    assert_eq!(s.agent_bg_result_shapes.len(), 1);
    assert_eq!(s.notifications, 1);
    assert_eq!(s.notifications_with_agent_tool_use_id, 1);
    assert_eq!(s.notifications_with_agent_task_id, 0);
    assert_eq!(s.snapshot_lines, 1);
    // backwards: the notification's id leads to the Agent call and its result
    assert_eq!(s.notified_ids.len(), 1);
    assert_eq!(s.notified_tools.get("Agent"), Some(&1));
    assert_eq!(s.notified_call_shapes.len(), 1);
    assert_eq!(s.notified_result_shapes.len(), 1);
    assert_eq!(s.notified_result_line_shapes.len(), 1);
    for shape in s
        .agent_bg_result_shapes
        .iter()
        .chain(&s.agent_bg_result_line_shapes)
        .chain(&s.notification_line_shapes)
        .chain(&s.snapshot_shapes)
        .chain(&s.notified_call_shapes)
        .chain(&s.notified_result_shapes)
        .chain(&s.notified_result_line_shapes)
    {
        assert!(only_keys_and_types(shape), "{shape}");
        assert!(
            !shape.contains("toolu_1") && !shape.contains("launched"),
            "{shape}"
        );
    }
    assert!(
        !is_tool_name("rm -rf /"),
        "a name with spaces is never printed"
    );
}

/// True when a shape holds nothing but quoted key names (no longer than 40), type names
/// and punctuation: no value from a log can be printed by this test.
fn only_keys_and_types(shape: &str) -> bool {
    const TYPES: [&str; 6] = ["string", "number", "bool", "null", "object", "array"];
    let mut rest = shape;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('"') {
            let Some(end) = after.find('"') else {
                return false;
            };
            if end > 40 {
                return false;
            }
            rest = &after[end + 1..];
        } else if let Some(t) = TYPES.iter().find(|t| rest.starts_with(**t)) {
            rest = &rest[t.len()..];
        } else if let Some(c) = rest.chars().next().filter(|c| "{}[]:, …".contains(*c)) {
            rest = &rest[c.len_utf8()..];
        } else {
            return false;
        }
    }
    true
}

#[test]
fn the_shape_check_refuses_values() {
    assert!(only_keys_and_types(
        r#"{"type": string, "x": array[object{"a": number}], …: bool}"#
    ));
    assert!(!only_keys_and_types(
        r#"{"type": "user"}"#.replace("\"user\"", "user").as_str()
    ));
    assert!(!only_keys_and_types(r#"{"type": 42}"#));
}
