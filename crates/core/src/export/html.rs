//! Self-contained HTML transcript: the content of the Markdown export, with collapsible
//! command outputs and diffs and no external assets (port of the reference's
//! `export/html.py`, without its syntax colouring).
//!
//! Everything from the log is escaped. Answers are rendered from Markdown with raw HTML
//! shown as text, so session content cannot inject markup or scripts.

use pulldown_cmark::{Event as Md, Options as MdOptions, Parser, Tag, html::push_html};

use super::markdown::{NO_OUTPUT, PASTE_TAG, cut, diff_label};
use super::transcript::{Item, Step, Transcript};
use super::{Options, fmt_duration, utc};
use crate::model::{EventBody, ToolResult};
use crate::state::diff::{FileDiff, diffs_for, is_file_change, more_files};
use crate::state::status::{CallStatus, result_status};

/// Outputs up to this long start expanded.
pub const OPEN_OUTPUT_LINES: usize = 6;
/// Diffs up to this long start expanded.
pub const OPEN_DIFF_LINES: usize = 12;
/// Longer prompts (pastes) start collapsed.
pub const LONG_PROMPT_LINES: usize = 15;

const CSS: &str = r#"
:root { --bg:#ffffff; --fg:#1f2328; --muted:#656d76; --line:#d0d7de; --code:#0d1117; --codefg:#e6edf3;
  --you:#ddf4ff; --ok:#1a7f37; --err:#cf222e; --warn:#9a6700; --add:#1f3d2a; --del:#4a1d22; }
@media (prefers-color-scheme: dark) { :root { --bg:#0d1117; --fg:#e6edf3; --muted:#8b949e; --line:#30363d; --code:#161b22;
  --you:#132339; --ok:#3fb950; --err:#f85149; --warn:#d29922; } }
* { box-sizing: border-box; }
body { margin:0; background:var(--bg); color:var(--fg); font:15px/1.55 system-ui,-apple-system,sans-serif; }
main { max-width: 980px; margin: 0 auto; padding: 24px 16px 80px; }
h1 { font-size: 1.6em; margin: 0 0 8px; } h2 { font-size: 1.15em; margin: 40px 0 12px;
  padding-top: 12px; border-top: 1px solid var(--line); }
.meta { color: var(--muted); font-size: .9em; } .meta code { color: var(--fg); }
.warn { border-left: 3px solid var(--warn); padding: 6px 12px; margin: 16px 0; font-size: .9em; }
.toolbar { position: sticky; top: 0; background: var(--bg); padding: 8px 0; z-index: 1;
  display: flex; gap: 8px; flex-wrap: wrap; border-bottom: 1px solid var(--line); }
button { font: inherit; font-size: .85em; padding: 4px 10px; border: 1px solid var(--line);
  background: var(--bg); color: var(--fg); border-radius: 6px; cursor: pointer; }
nav details { margin: 12px 0; } nav ol { margin: 6px 0; padding-left: 28px; columns: 2; font-size: .9em; }
nav a { color: var(--fg); text-decoration: none; } nav a:hover { text-decoration: underline; }
.you { background: var(--you); border-radius: 8px; padding: 10px 14px; white-space: pre-wrap;
  overflow-wrap: anywhere; }
.who { font-weight: 600; margin: 16px 0 4px; font-size: .9em; color: var(--muted); }
.answer > :first-child { margin-top: 0; } .answer pre { white-space: pre-wrap; }
.note { color: var(--muted); font-style: italic; }
.thinking { color: var(--muted); border-left: 3px solid var(--line); padding-left: 12px; white-space: pre-wrap; }
.step { margin: 14px 0; } .status { font-size: .85em; margin-left: 6px; }
.ok { color: var(--ok); } .err { color: var(--err); font-weight: 600; } .warnc { color: var(--warn); }
pre, code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 13px; }
pre { background: var(--code); color: var(--codefg); padding: 10px 12px; border-radius: 6px;
  overflow-x: auto; margin: 6px 0; }
.cmd { border-left: 3px solid var(--ok); } .cmd.failed { border-left-color: var(--err); }
details > summary { cursor: pointer; color: var(--muted); font-size: .9em; }
.diff span { display: block; } .diff .a { background: var(--add); } .diff .d { background: var(--del); }
.diff .h { color: #79c0ff; } .diff .n { color: #6e7681; user-select: none; }
.tool { font-size: .9em; color: var(--muted); margin: 4px 0; } .tool b { color: var(--fg); font-weight: 600; }
.sub { color: #a371f7; font-weight: 600; }
.todo { list-style: none; padding-left: 4px; }
"#;

const JS: &str = r#"
function setAll(open){document.querySelectorAll('main details.fold').forEach(d=>d.open=open);}
"#;

/// HTML-escaped text (quotes too).
pub fn e(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            c => out.push(c),
        }
    }
    out
}

/// Markdown to HTML with raw HTML shown as text.
pub fn markdown(text: &str) -> String {
    let options = MdOptions::ENABLE_TABLES | MdOptions::ENABLE_STRIKETHROUGH;
    let events = Parser::new_ext(text, options).map(|ev| match ev {
        Md::Html(raw) | Md::InlineHtml(raw) => Md::Text(raw),
        // a link to anything but a page or an address runs nothing from the export
        Md::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) if !safe_link(&dest_url) => Md::Start(Tag::Link {
            link_type,
            dest_url: "#".into(),
            title,
            id,
        }),
        other => other,
    });
    let mut out = String::new();
    push_html(&mut out, events);
    out
}

/// A link the export keeps: a web page, a mail address, or a relative path or anchor.
/// Any other scheme (`javascript:`, `data:`, `file:`) could run or read something when
/// the exported file is opened (review 2026-12-02).
fn safe_link(url: &str) -> bool {
    let Some(colon) = url.find(':') else {
        return true;
    };
    let scheme = &url[..colon];
    if !scheme
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return true; // not a scheme: "a/b:c" is a path
    }
    matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "mailto"
    )
}

fn status(r: Option<&ToolResult>) -> String {
    let Some(r) = r else {
        return r#"<span class="status warnc">no result recorded</span>"#.into();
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
            format!(r#"<span class="status err">✗ failed{code}{dur}</span>"#)
        }
        CallStatus::Denied => format!(r#"<span class="status err">⊘ denied{dur}</span>"#),
        CallStatus::Interrupted => {
            format!(r#"<span class="status warnc">■ interrupted{dur}</span>"#)
        }
        CallStatus::Note => format!(
            r#"<span class="status warnc">~ {}{dur}</span>"#,
            e(r.benign_nonzero.as_deref().unwrap_or(""))
        ),
        CallStatus::Running | CallStatus::Stale => {
            r#"<span class="status warnc">no result recorded</span>"#.into()
        }
        CallStatus::Ok => format!(r#"<span class="status ok">✓{dur}</span>"#),
    }
}

/// A code block as the reference's highlighter wrote it, without the colours: `&`, `<`
/// and `>` escaped, and one newline at the end.
fn code(text: &str, class: &str) -> String {
    let attr = if class.is_empty() {
        String::new()
    } else {
        format!(r#" class="{class}""#)
    };
    let escaped = text
        .trim_end_matches('\n')
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!("<pre{attr}>{escaped}\n</pre>")
}

fn diff(d: &FileDiff, limit: Option<usize>, note: &str) -> String {
    let summary = format!(
        r#"<b>{}</b> <code>{}</code> <span class="ok">+{}</span> <span class="err">−{}</span>{note}"#,
        diff_label(d.kind),
        e(&d.path),
        d.added(),
        d.removed()
    );
    let (body, size) = if let (Some(content), true) = (&d.content, d.hunks.is_empty()) {
        (code(&cut(content, limit), ""), content.lines().count())
    } else {
        let mut rows = Vec::new();
        for h in &d.hunks {
            let head = if d.approximate {
                "@@".to_string()
            } else {
                format!("@@ -{} +{} @@", h.old_start, h.new_start)
            };
            rows.push(format!(r#"<span class="h">{head}</span>"#));
            for line in &h.lines {
                let class = match line.chars().next() {
                    Some('+') => "a",
                    Some('-') => "d",
                    _ => "",
                };
                rows.push(format!(r#"<span class="{class}">{}</span>"#, e(line)));
            }
        }
        // at least one row: 0 would underflow `limit - head` (review STO-3)
        if let Some(limit) = limit.map(|l| l.max(1)).filter(|l| rows.len() > *l) {
            let head = 1.max(limit / 4); // cut whole rows, never inside a tag
            let omitted = format!(
                r#"<span class="n">… {} lines omitted …</span>"#,
                rows.len() - limit
            );
            let tail = rows[rows.len() - (limit - head)..].to_vec();
            rows.truncate(head);
            rows.push(omitted);
            rows.extend(tail);
        }
        let n = rows.len();
        (format!(r#"<pre class="diff">{}</pre>"#, rows.concat()), n)
    };
    let open = if size <= OPEN_DIFF_LINES { " open" } else { "" };
    format!(r#"<details class="fold step"{open}><summary>{summary}</summary>{body}</details>"#)
}

fn step(s: &Step, limit: Option<usize>, cmds: bool, diffs: bool) -> String {
    let (c, r) = (&s.call, s.result.as_ref());
    let sub = if s.sidechain {
        r#"<span class="sub">subagent</span> "#
    } else {
        ""
    };
    let input = |k: &str| {
        c.input
            .get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let mut out = Vec::new();
    let changes = is_file_change(c, r);
    if c.name == "Bash" {
        if cmds {
            let desc = Some(input("description"))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| "command".into());
            let failed = if matches!(result_status(r), CallStatus::Error | CallStatus::Denied) {
                "cmd failed"
            } else {
                "cmd"
            };
            out.push(format!(
                r#"<div class="step">{sub}<b>$</b> {} {}"#,
                e(&desc),
                status(r)
            ));
            out.push(code(&input("command"), failed));
            if let Some(r) =
                r.filter(|r| !r.content.trim().is_empty() && r.content.trim() != NO_OUTPUT)
            {
                let text = cut(&r.content, limit);
                let n = text.lines().count();
                let open = if n <= OPEN_OUTPUT_LINES { " open" } else { "" };
                let s = if n == 1 { "" } else { "s" };
                out.push(format!(r#"<details class="fold"{open}><summary>output · {n} line{s}</summary><pre>{}</pre></details>"#, e(&text)));
            }
            if let Some(p) = r.and_then(|r| r.spilled_path.as_ref()) {
                out.push(format!(r#"<div class="note">Full output was saved by Claude Code to <code>{}</code>.</div>"#, e(&p.to_string_lossy())));
            }
            out.push("</div>".into());
        }
        if diffs && changes {
            out.extend(diffs_for(c, r).iter().map(|d| diff(d, limit, "")));
            let n = more_files(r);
            if n > 0 {
                out.push(format!(
                    r#"<div class="note">…and {n} more changed files.</div>"#
                ));
            }
        }
    } else if changes {
        if diffs {
            let st = result_status(r);
            let note = if matches!(st, CallStatus::Ok | CallStatus::Running) {
                String::new()
            } else {
                format!(r#" {} <span class="err">not applied</span>"#, status(r))
            };
            out.extend(
                diffs_for(c, r)
                    .iter()
                    .map(|d| format!("{sub}{}", diff(d, limit, &note))),
            );
        }
    } else if cmds {
        let (label, detail) = crate::adapter::claude::summary::tool_summary(&c.name, &c.input);
        let detail: String = detail
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(200)
            .collect();
        out.push(format!(
            r#"<div class="tool">{sub}<b>{}</b> <code>{}</code> {}</div>"#,
            e(&label),
            e(&detail),
            status(r)
        ));
    }
    out.join("\n")
}

fn item(event: &crate::model::Event, thinking: bool) -> Option<String> {
    match &event.body {
        EventBody::AssistantText(t) => {
            let class = if t.r#final { "answer" } else { "answer note" };
            let sub = if event.sidechain {
                r#"<span class="sub">subagent</span> "#
            } else {
                ""
            };
            Some(format!(
                r#"<div class="who">{sub}Claude</div><div class="{class}">{}</div>"#,
                markdown(&t.text)
            ))
        }
        EventBody::Thinking(t) if thinking => Some(format!(
            r#"<details class="fold"><summary>thinking</summary><div class="thinking">{}</div></details>"#,
            e(t.text.trim())
        )),
        EventBody::Notice(n) if super::shown_notice(&n.kind) => {
            let text: String = n
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(300)
                .collect();
            Some(format!(
                r#"<div class="note">{}: {}</div>"#,
                e(&n.kind.replace('_', " ")),
                e(&text)
            ))
        }
        EventBody::Compaction(c) => Some(format!(
            r#"<div class="note">— conversation compacted ({}) —</div>"#,
            e(c.trigger.as_deref().unwrap_or("manual"))
        )),
        _ => None,
    }
}

fn prompt(p: &crate::model::UserPrompt) -> Vec<String> {
    let text = PASTE_TAG.replace_all(&p.text, "").trim().to_string();
    let who = if p.queued {
        "You (sent while Claude was working)"
    } else {
        "You"
    };
    let n = text.lines().count();
    let mut parts = Vec::new();
    if n > LONG_PROMPT_LINES {
        let first: String = text
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(120)
            .collect();
        parts.push(format!(
            r#"<div class="who">{who}</div><details class="fold"><summary>{} · {n} lines</summary><div class="you">{}</div></details>"#,
            e(&first),
            e(&text)
        ));
    } else {
        parts.push(format!(
            r#"<div class="who">{who}</div><div class="you">{}</div>"#,
            e(&text)
        ));
    }
    if p.images > 0 {
        parts.push(format!(
            r#"<div class="note">[{} image(s) attached]</div>"#,
            p.images
        ));
    }
    parts
}

/// The HTML export.
pub fn render(t: &Transcript, o: &Options) -> String {
    let limit = (!o.full).then_some(o.lines);
    let only = o.only.as_deref();
    let (conv, cmds, diffs) = (
        matches!(only, None | Some("conversation")),
        matches!(only, None | Some("commands")),
        matches!(only, None | Some("diffs")),
    );
    let m = &t.meta;
    let title = m.title.as_deref().unwrap_or("Claude Code session");
    let mut body: Vec<String> = Vec::new();
    let mut index: Vec<String> = Vec::new();
    for turn in &t.turns {
        let mut parts: Vec<String> = Vec::new();
        if let (true, Some((_, p))) = (conv, &turn.prompt) {
            parts.extend(prompt(p));
        }
        for it in &turn.items {
            match it {
                Item::Step(i) => parts
                    .extend(Some(step(&t.steps[*i], limit, cmds, diffs)).filter(|s| !s.is_empty())),
                Item::Event(ev) if conv => parts.extend(item(ev, o.thinking)),
                Item::Event(_) => {}
            }
        }
        if parts.is_empty() {
            continue;
        }
        let anchor = format!("turn-{}", turn.number);
        let heading = match (&turn.prompt, turn.number) {
            (_, 0) => "Before the first prompt".to_string(),
            (Some((ev, _)), n) => format!("Turn {n} · {}", utc(ev.ts.as_deref(), false)),
            (None, n) => format!("Turn {n}"),
        };
        body.push(
            format!(r#"<section id="{anchor}"><h2>{heading}</h2>"#)
                + "\n"
                + &parts.join("\n")
                + "</section>",
        );
        if let Some((_, p)) = &turn.prompt {
            let preview: String = PASTE_TAG
                .replace_all(&p.text, "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(90)
                .collect();
            index.push(format!(
                r##"<li value="{}"><a href="#{anchor}">{}</a></li>"##,
                turn.number,
                e(&preview)
            ));
        }
    }
    if conv {
        body.extend(tail(t));
    }
    let stem = t
        .path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let only_note = only.map(|x| format!(" (only {x})")).unwrap_or_default();
    let meta = format!(
        r#"<div class="meta">Session <code>{}</code> · project <code>{}</code><br>{} → {} · Claude Code {} · {} turns · exported by ccboard {}{}</div>"#,
        e(m.session_id.as_deref().unwrap_or(&stem)),
        e(m.cwd.as_deref().unwrap_or("?")),
        e(&utc(m.started.as_deref(), true)),
        e(&utc(m.last.as_deref(), true)),
        e(m.claude_version.as_deref().unwrap_or("?")),
        m.turns,
        super::now_utc(),
        e(&only_note)
    );
    let nav = if index.is_empty() {
        String::new()
    } else {
        format!(
            "<nav><details><summary>Turns ({})</summary><ol>{}</ol></details></nav>",
            index.len(),
            index.concat()
        )
    };
    let title = e(title);
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{CSS}</style></head>\n<body><main>\n<h1>{title}</h1>\n{meta}\n<div class=\"warn\"><b>Contains command output verbatim</b>, which may include secrets. Review before sharing.</div>\n<div class=\"toolbar\"><button onclick=\"setAll(true)\">expand all</button><button onclick=\"setAll(false)\">collapse all</button></div>\n{nav}\n{}\n</main><script>{JS}</script></body></html>\n",
        body.concat()
    )
}

fn tail(t: &Transcript) -> Vec<String> {
    let mut out = Vec::new();
    if !t.notes.is_empty() {
        out.push(format!(
            r#"<section id="notes"><h2>Notes</h2><div class="answer">{}</div></section>"#,
            markdown(&t.notes)
        ));
    }
    if !t.todos.is_empty() {
        let items: String = t
            .todos
            .iter()
            .map(|i| {
                let mark = match i.status.as_str() {
                    "completed" => "☑",
                    "in_progress" => "◐",
                    _ => "☐",
                };
                format!("<li>{mark} {}</li>", e(&i.subject))
            })
            .collect();
        out.push(format!(
            r#"<section id="todo"><h2>To-do list</h2><ul class="todo">{items}</ul></section>"#
        ));
    }
    out
}
