//! A pull-request-style summary of what Claude did (port of the reference's
//! `export/review.py`): what you asked; per file changed, in order of first change, the
//! net diff from before the first change to after the last, with the note Claude wrote
//! before each change; the commands that mattered; the open to-dos. Rebuilt from the
//! log, not from git: git mixes your edits with Claude's.

use std::sync::LazyLock;

use regex::Regex;

use super::markdown::{cut, diff_md, fence, status};
use super::transcript::Transcript;
use super::{Options, utc};
use crate::model::{Event, EventBody};
use crate::state::diff::{diffs_for, is_file_change};
use crate::state::testruns::{detect, parse_output};
use crate::state::turns::normalize;
use crate::state::versions::{changes_of, first_originals_from_log, versions};

/// Characters of a "why" note kept.
pub const WHY_CHARS: usize = 300;

/// Builds, lint and type checks (tests come from `detect`); "build" alone would also
/// match `rm -rf build`, so it counts only as a tool's subcommand.
static MATTERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:^|[;&|]\s*)(?:\w+=\S+\s+)*(?:make|ruff|eslint|flake8|mypy|pyright|tsc)\b|\b(?:npm|pnpm|yarn|bun|cargo|go|docker|gradle|mvn)\s+(?:run\s+)?(?:build|lint|check|vet)\b|\buv run (?:ruff|mypy|pyright)\b",
    )
    .unwrap()
});

/// A path relative to the project, or with the given home as `~` (none, "" or "/" is no
/// home: "/" turned every slash into "~"; review STO-16).
fn rel(path: &str, root: Option<&str>, home: Option<&str>) -> String {
    if let Some(root) = root
        && let Some(rest) = path.strip_prefix(&format!("{}/", root.trim_end_matches('/')))
    {
        return rest.to_string();
    }
    let home = home
        .map(|h| h.trim_end_matches('/'))
        .filter(|h| !h.is_empty());
    match home.and_then(|h| path.strip_prefix(h)) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_string(),
    }
}

/// Paths changed this session, in order of their first change.
pub fn changed_files(events: &[Event]) -> Vec<String> {
    let mut calls = std::collections::HashMap::new();
    let mut seen: Vec<String> = Vec::new();
    for e in events {
        match &e.body {
            EventBody::ToolCall(c) => {
                calls.insert(c.id.clone(), c.clone());
            }
            EventBody::ToolResult(r) if !r.is_error => {
                let Some(c) = calls.get(&r.tool_use_id) else {
                    continue;
                };
                if !is_file_change(c, Some(r)) {
                    continue;
                }
                for d in diffs_for(c, Some(r)) {
                    let p = normalize(&d.path);
                    if !seen.contains(&p) {
                        seen.push(p);
                    }
                }
            }
            _ => {}
        }
    }
    seen
}

/// For each (turn, seq) of a change: the last answer or note before it in that turn.
pub fn reasons(events: &[Event], changes: &[(u32, u64)]) -> Vec<String> {
    let texts: Vec<(u32, u64, &str)> = events
        .iter()
        .filter(|e| !e.sidechain)
        .filter_map(|e| match &e.body {
            EventBody::AssistantText(t) if !t.is_error => Some((e.turn, e.seq, t.text.as_str())),
            _ => None,
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    for (turn, seq) in changes {
        let Some((_, _, text)) = texts.iter().rev().find(|(t, s, _)| t == turn && s < seq) else {
            continue;
        };
        let why = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let more = if why.chars().count() > WHY_CHARS {
            "…"
        } else {
            ""
        };
        let why: String = why.chars().take(WHY_CHARS).collect::<String>() + more;
        if !out.contains(&why) {
            out.push(why);
        }
    }
    out
}

/// difflib's `unified_diff` with file headers and `-a,b +c,d` hunk ranges.
pub fn unified(old: &str, new: &str, name: &str) -> Vec<String> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let diff = similar::TextDiff::from_slices(&old, &new);
    let range = |r: std::ops::Range<usize>| {
        let len = r.len();
        match len {
            1 => format!("{}", r.start + 1),
            0 => format!("{},0", r.start),
            _ => format!("{},{len}", r.start + 1),
        }
    };
    let mut out = Vec::new();
    for group in diff.grouped_ops(3) {
        let (Some(first), Some(last)) = (group.first(), group.last()) else {
            continue;
        };
        if out.is_empty() {
            out.push(format!("--- {name}"));
            out.push(format!("+++ {name}"));
        }
        let old_r = first.old_range().start..last.old_range().end;
        let new_r = first.new_range().start..last.new_range().end;
        out.push(format!("@@ -{} +{} @@", range(old_r), range(new_r)));
        for op in &group {
            for change in diff.iter_changes(op) {
                let mark = match change.tag() {
                    similar::ChangeTag::Equal => ' ',
                    similar::ChangeTag::Delete => '-',
                    similar::ChangeTag::Insert => '+',
                };
                out.push(format!("{mark}{}", change.value()));
            }
        }
    }
    out
}

fn file_section(
    t: &Transcript,
    path: &str,
    originals: &std::collections::HashMap<String, Option<String>>,
    limit: Option<usize>,
    home: Option<&str>,
    out: &mut Vec<String>,
) {
    let root = t.meta.cwd.as_deref();
    let pairs = changes_of(&t.events, path);
    out.extend([
        String::new(),
        format!("## {}", rel(path, root, home)),
        String::new(),
    ]);
    let at: Vec<(u32, u64)> = pairs.iter().map(|(_, e, _)| (e.turn, e.seq)).collect();
    for why in reasons(&t.events, &at) {
        out.push(format!("> {why}"));
        out.push(">".into());
    }
    if out.last().is_some_and(|l| l == ">") {
        *out.last_mut().unwrap() = String::new();
    }
    let vs = versions(&t.events, path, originals);
    let start = vs.first().and_then(|v| v.before.clone());
    let end = vs.last().and_then(|v| v.after.clone());
    if let (Some(start), Some(end)) = (start, end) {
        let name = rel(path, root, home);
        let diff = unified(&start, &end, &name);
        let n = pairs.len();
        let changes = format!("{n} change{}", if n == 1 { "" } else { "s" });
        if diff.is_empty() {
            out.push(format!("_{changes}, no net difference_"));
        } else {
            out.push(format!("_net diff over {changes}_"));
            out.extend([String::new(), fence(&cut(&diff.join("\n"), limit), "diff")]);
        }
        return;
    }
    out.push("_The file could not be rebuilt from the log; its changes one by one:_".into());
    for (c, ce, r) in &pairs {
        for d in diffs_for(c, Some(r))
            .iter()
            .filter(|d| normalize(&d.path) == path)
        {
            out.extend([
                String::new(),
                format!("turn {}: {}", ce.turn, diff_md(d, limit, "")),
            ]);
        }
    }
}

fn commands(t: &Transcript) -> Vec<String> {
    // each call's turn, once: a search through every event per command was
    // O(steps × events) (review STO-8)
    let turns: std::collections::HashMap<&str, u32> = t
        .events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::ToolCall(c) => Some((c.id.as_str(), e.turn)),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for s in t
        .steps
        .iter()
        .filter(|s| s.call.name == "Bash" && !s.sidechain)
    {
        let command = s
            .call
            .input
            .get("command")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let framework = detect(command);
        if framework.is_none() && !MATTERS.is_match(command) {
            continue;
        }
        let r = s.result.as_ref();
        let mut counts = String::new();
        if let (Some(fw), Some(r)) = (framework, r) {
            let run = parse_output(fw, &r.content);
            if run.parsed {
                let failed = if run.ok() {
                    String::new()
                } else {
                    format!(", {} failed", run.failed + run.errors)
                };
                counts = format!(" · {} passed{failed}", run.passed);
            }
        }
        let first: String = crate::state::first_line(command)
            .chars()
            .take(160)
            .collect();
        let turn = turns.get(s.call.id.as_str()).copied().unwrap_or(0);
        out.push(format!("- turn {turn}: `{first}` — {}{counts}", status(r)));
    }
    out
}

/// The review export.
pub fn render(t: &Transcript, o: &Options) -> String {
    let limit = (!o.full).then_some(o.lines);
    let m = &t.meta;
    let stem = t
        .path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let title = m
        .title
        .clone()
        .or_else(|| m.cwd.clone())
        .unwrap_or_else(|| stem.clone());
    let mut out = vec![format!("# Review: {title}"), String::new()];
    out.push(format!(
        "_{} · {} turns · session `{stem}` · from ccboard_",
        utc(m.started.as_deref(), true),
        t.turns.len()
    ));
    out.extend([String::new(), "## What you asked".into(), String::new()]);
    for turn in &t.turns {
        if let Some((_, p)) = &turn.prompt {
            let first: String = crate::state::first_line(&p.text)
                .chars()
                .take(200)
                .collect();
            out.push(format!("{}. {first}", turn.number));
        }
    }
    // one pass over the log for every file's first original (review STA-16), unless the
    // caller already has them (a redacted export, review STO-18)
    let read;
    let originals = match &t.originals {
        Some(given) => given,
        None => {
            read = first_originals_from_log(&t.path);
            &read
        }
    };
    for path in changed_files(&t.events) {
        file_section(t, &path, originals, limit, o.home.as_deref(), &mut out);
    }
    let cmds = commands(t);
    if !cmds.is_empty() {
        out.extend([
            String::new(),
            "## Commands that mattered".into(),
            String::new(),
        ]);
        out.extend(cmds);
    }
    let open: Vec<String> = t
        .todos
        .iter()
        .filter(|i| i.status != "completed")
        .map(|i| {
            format!(
                "- [{}] {}",
                if i.status == "in_progress" { "~" } else { " " },
                i.subject
            )
        })
        .collect();
    if !open.is_empty() {
        out.extend([String::new(), "## Open to-dos".into(), String::new()]);
        out.extend(open);
    }
    out.join("\n").trim_end().to_string() + "\n"
}
