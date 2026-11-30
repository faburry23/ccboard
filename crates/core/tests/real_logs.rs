//! Opt-in: parse every local Claude Code log and fail on any unknown shape.
//!
//! `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`
//!
//! The logs are private: this prints counts only, never log content. Panic messages
//! are silenced because they can quote the text being parsed.

use std::path::{Path, PathBuf};

use ccboard_core::adapter::Adapter;
use ccboard_core::adapter::claude::ClaudeAdapter;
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
