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
