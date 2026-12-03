//! Markdown transcript: prompts, answers, commands with output, edits as diffs, the
//! final to-do list. Long outputs are cut to their head and tail unless `full` (port
//! of the reference's `export/markdown.py`).

use std::sync::LazyLock;

use regex::Regex;

use super::transcript::{Item, Step, Transcript};
use super::{Options, fmt_duration, utc};
use crate::model::{EventBody, ToolResult};
use crate::state::diff::{DiffKind, FileDiff, diffs_for, is_file_change, more_files};
use crate::state::status::{CallStatus, result_status};

/// Share of the line budget kept from the start of a long output; the rest is the end.
pub const HEAD_SHARE: f64 = 0.25;
/// The warning at the top of every export that contains output.
pub const WARNING: &str =
    "> **Contains command output verbatim**, which may include secrets. Review before sharing.";
/// Bash's "nothing printed" result.
pub const NO_OUTPUT: &str = "(Bash completed with no output)";

/// Lines that only open or close a paste.
pub static PASTE_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*</?pasted_content[^>]*>\s*$").unwrap());

/// The code-block language for a file's extension.
pub fn lang(path: &str) -> &'static str {
    let ext = path
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "py" => "python",
        "js" => "javascript",
        "ts" => "typescript",
        "tsx" => "tsx",
        "rs" => "rust",
        "go" => "go",
        "sh" => "bash",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "md" => "markdown",
        "html" => "html",
        "css" => "css",
        "sql" => "sql",
        "r" => "r",
        "tex" => "latex",
        _ => "",
    }
}

/// A code block whose fence is longer than any backtick run inside it.
pub fn fence(body: &str, lang: &str) -> String {
    let longest = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(3.max(longest + 1));
    format!("{ticks}{lang}\n{}\n{ticks}", body.trim_end_matches('\n'))
}

/// At most `limit` lines (at least one): the head and the tail, with the count of what
/// was left out.
pub fn cut(text: &str, limit: Option<usize>) -> String {
    let lines: Vec<&str> = text.trim_end_matches('\n').lines().collect();
    // 0 would underflow `limit - head` (review STO-3)
    let limit = limit.map(|l| l.max(1));
    let Some(limit) = limit.filter(|l| lines.len() > *l) else {
        return lines.join("\n");
    };
    let head = 1.max((limit as f64 * HEAD_SHARE) as usize);
    let tail = limit - head;
    let omitted = format!("… {} lines omitted …", lines.len() - limit);
    let mut out: Vec<&str> = lines[..head].to_vec();
    out.push(&omitted);
    out.extend(&lines[lines.len() - tail..]);
    out.join("\n")
}

/// How a call ended, in Markdown.
pub fn status(r: Option<&ToolResult>) -> String {
    let Some(r) = r else {
        return "_no result recorded_".into();
    };
    let dur = r
        .duration_ms
        .map(|ms| format!(" · {}", fmt_duration(ms)))
        .unwrap_or_default();
    match result_status(Some(r)) {
        CallStatus::Error => {
            let code = r
                .exit_code
                .map(|c| format!(" (exit {c})"))
                .unwrap_or_default();
            format!("**✗ failed{code}**{dur}")
        }
        CallStatus::Denied => format!("**⊘ denied**{dur}"),
        CallStatus::Interrupted => format!("■ interrupted{dur}"),
        CallStatus::Note => format!("~ {}{dur}", r.benign_nonzero.as_deref().unwrap_or("")),
        CallStatus::Running | CallStatus::Stale => "_no result recorded_".into(),
        CallStatus::Ok => format!("✓{dur}"),
    }
}

/// A diff's label.
pub fn diff_label(kind: DiffKind) -> &'static str {
    match kind {
        DiffKind::Edit => "✎ edit",
        DiffKind::Create => "+ new file",
        DiffKind::Overwrite => "✎ rewrite",
        DiffKind::Write => "✎ write",
        DiffKind::Bash => "$ changed by the command",
    }
}

/// One file's diff in Markdown.
pub fn diff_md(d: &FileDiff, limit: Option<usize>, note: &str) -> String {
    let head = format!(
        "**{}** `{}` (+{} −{}){note}",
        diff_label(d.kind),
        d.path,
        d.added(),
        d.removed()
    );
    if let (Some(content), true) = (&d.content, d.hunks.is_empty()) {
        return format!("{head}\n\n{}", fence(&cut(content, limit), lang(&d.path)));
    }
    let mut body: Vec<String> = Vec::new();
    for h in &d.hunks {
        body.push(if d.approximate {
            "@@".into()
        } else {
            format!("@@ -{} +{} @@", h.old_start, h.new_start)
        });
        body.extend(h.lines.iter().cloned());
    }
    format!("{head}\n\n{}", fence(&cut(&body.join("\n"), limit), "diff"))
}

fn step_md(s: &Step, limit: Option<usize>, commands: bool, diffs: bool) -> Vec<String> {
    let (c, r) = (&s.call, s.result.as_ref());
    let sub = if s.sidechain { "_(subagent)_ " } else { "" };
    let mut out = Vec::new();
    let changes = is_file_change(c, r);
    let input = |k: &str| {
        c.input
            .get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    if c.name == "Bash" {
        if commands {
            let desc = input("description");
            let desc = if desc.is_empty() {
                "command".to_string()
            } else {
                desc
            };
            out.push(format!("{sub}**$** {desc} — {}", status(r)));
            out.push(fence(&input("command"), "bash"));
            if let Some(r) =
                r.filter(|r| !r.content.trim().is_empty() && r.content.trim() != NO_OUTPUT)
            {
                out.push(fence(&cut(&r.content, limit), ""));
            }
            if let Some(p) = r.and_then(|r| r.spilled_path.as_ref()) {
                out.push(format!(
                    "_Full output was saved by Claude Code to `{}`._",
                    p.display()
                ));
            }
        }
        if diffs && changes {
            out.extend(diffs_for(c, r).iter().map(|d| diff_md(d, limit, "")));
            let n = more_files(r);
            if n > 0 {
                out.push(format!("_…and {n} more changed files._"));
            }
        }
    } else if changes {
        if diffs {
            let st = result_status(r);
            let note = if matches!(st, CallStatus::Ok | CallStatus::Running) {
                String::new()
            } else {
                format!(" — {}, not applied", status(r))
            };
            out.extend(
                diffs_for(c, r)
                    .iter()
                    .map(|d| format!("{sub}{}", diff_md(d, limit, &note))),
            );
        }
    } else if commands {
        let (label, detail) = crate::adapter::claude::summary::tool_summary(&c.name, &c.input);
        let detail: String = detail
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(200)
            .collect();
        let code = if detail.is_empty() {
            String::new()
        } else {
            format!("`{detail}`")
        };
        out.push(
            format!("- {sub}_{label}_ {code} {}", status(r))
                .trim_end()
                .to_string(),
        );
    }
    out
}

/// One non-call item of a turn, when the conversation is shown.
fn item_md(event: &crate::model::Event, thinking: bool) -> Option<String> {
    match &event.body {
        EventBody::AssistantText(t) => {
            let who = if event.sidechain {
                "Claude (subagent)"
            } else {
                "Claude"
            };
            Some(format!("**{who}:**\n\n{}", t.text.trim()))
        }
        EventBody::Thinking(t) if thinking => {
            let body: Vec<String> = t.text.trim().lines().map(|l| format!("> {l}")).collect();
            Some(format!("> _thinking_\n>\n{}", body.join("\n")))
        }
        EventBody::Notice(n) if super::shown_notice(&n.kind) => {
            let text: String = n
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(300)
                .collect();
            Some(format!("_{}: {text}_", n.kind.replace('_', " ")))
        }
        EventBody::Compaction(c) => Some(format!(
            "---\n\n_Conversation compacted ({})._\n\n---",
            c.trigger.as_deref().unwrap_or("manual")
        )),
        _ => None,
    }
}

/// The Markdown export.
pub fn render(t: &Transcript, o: &Options) -> String {
    let limit = (!o.full).then_some(o.lines);
    let only = o.only.as_deref();
    let (conv, cmds, diffs) = (
        matches!(only, None | Some("conversation")),
        matches!(only, None | Some("commands")),
        matches!(only, None | Some("diffs")),
    );
    let m = &t.meta;
    let stem = t.path.file_stem().unwrap_or_default().to_string_lossy();
    let mut doc = vec![
        format!("# {}", m.title.as_deref().unwrap_or("Claude Code session")),
        String::new(),
    ];
    doc.push(format!(
        "- Session: `{}`",
        m.session_id.as_deref().unwrap_or(&stem)
    ));
    doc.push(format!("- Project: `{}`", m.cwd.as_deref().unwrap_or("?")));
    doc.push(format!(
        "- Time: {} → {}",
        utc(m.started.as_deref(), true),
        utc(m.last.as_deref(), true)
    ));
    doc.push(format!(
        "- Claude Code: {} · {} turns",
        m.claude_version.as_deref().unwrap_or("?"),
        m.turns
    ));
    let only_note = only.map(|x| format!(" (only {x})")).unwrap_or_default();
    doc.push(format!(
        "- Exported by ccboard on {}{only_note}",
        super::now_utc()
    ));
    doc.extend([String::new(), WARNING.to_string(), String::new()]);
    for turn in &t.turns {
        let mut block: Vec<String> = Vec::new();
        if let (true, Some((_, p))) = (conv, &turn.prompt) {
            let text = PASTE_TAG.replace_all(&p.text, "").trim().to_string();
            let quoted: Vec<String> = text
                .lines()
                .map(|l| {
                    if l.is_empty() {
                        ">".into()
                    } else {
                        format!("> {l}")
                    }
                })
                .collect();
            let queued = if p.queued {
                " (sent while Claude was working)"
            } else {
                ""
            };
            block.push(format!("**You{queued}:**\n\n{}", quoted.join("\n")));
            if p.images > 0 {
                block.push(format!("_[{} image(s) attached]_", p.images));
            }
        }
        for item in &turn.items {
            match item {
                Item::Step(i) => block.extend(step_md(&t.steps[*i], limit, cmds, diffs)),
                Item::Event(e) if conv => block.extend(item_md(e, o.thinking)),
                Item::Event(_) => {}
            }
        }
        if block.is_empty() {
            continue;
        }
        let when = turn
            .prompt
            .as_ref()
            .map(|(e, _)| utc(e.ts.as_deref(), false));
        let title = match (turn.number, when) {
            (0, _) => "## Before the first prompt".to_string(),
            (n, Some(w)) => format!("## Turn {n} · {w}"),
            (n, None) => format!("## Turn {n}"),
        };
        doc.push(title);
        doc.push(String::new());
        doc.extend(block.join("\n\n").lines().map(str::to_string));
        doc.push(String::new());
    }
    if conv {
        tail(t, &mut doc);
    }
    doc.join("\n").trim_end().to_string() + "\n"
}

fn tail(t: &Transcript, doc: &mut Vec<String>) {
    if !t.notes.is_empty() {
        doc.extend(["## Notes".to_string(), String::new()]);
        doc.extend(t.notes.lines().map(str::to_string));
        doc.push(String::new());
    }
    if !t.marks.is_empty() {
        doc.extend(["## Bookmarks".to_string(), String::new()]);
        for m in &t.marks {
            let label = if m.label.is_empty() {
                String::new()
            } else {
                format!(": {}", m.label)
            };
            doc.push(format!("- turn {}{label}", m.turn));
        }
        doc.push(String::new());
    }
    if !t.todos.is_empty() {
        doc.extend(["## To-do list".to_string(), String::new()]);
        for i in &t.todos {
            let check = if i.status == "completed" { "x" } else { " " };
            let doing = if i.status == "in_progress" {
                " _(in progress)_"
            } else {
                ""
            };
            doc.push(format!("- [{check}] {}{doing}", i.subject));
        }
        doc.push(String::new());
    }
}
