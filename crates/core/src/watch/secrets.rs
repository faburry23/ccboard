//! Secrets that reached the session log (port of the reference's `watch/secrets.py`).
//!
//! A token printed by a command, read from a `.env`, written into a file or pasted in a
//! prompt is now in Claude Code's log and in the archive. Say so as it happens, naming
//! the kind and the place, never the value.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::adapter::claude::bounded::BoundedMap;
use crate::export::redact::find;
use crate::model::{Event, EventBody, Finding, FindingKind, FindingLevel, ToolCall};

/// Characters of a result scanned.
pub const OUTPUT_MAX: usize = 200_000;
/// git log / rev-list output: hashes, not secrets.
static HASH_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[0-9a-f]{7,40}\b").unwrap());

fn name(rule: &str) -> &str {
    match rule {
        "private-key" => "private key",
        "anthropic-key" => "Anthropic API key",
        "openai-key" => "OpenAI API key",
        "github-token" => "GitHub token",
        "aws-access-key" => "AWS access key",
        "slack-token" => "Slack token",
        "google-api-key" => "Google API key",
        "stripe-key" => "Stripe key",
        "jwt" => "JSON web token",
        "bearer-token" => "bearer token",
        "url-password" => "password in a URL",
        "secret-assignment" => "secret assignment",
        "secret-field" => "secret field",
        "random-token" => "random-looking token",
        other => other,
    }
}

fn place(where_: &str) -> &str {
    match where_ {
        "output" => "command output",
        "prompt" => "your prompt",
        "file" => "a file Claude wrote",
        _ => "a command",
    }
}

/// Tools that write text into a file: their call is scanned, their result (an echo of
/// the call) is not.
const EDITS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];

/// The text an edit tool writes: Write's `content`, Edit's `new_string`, every
/// MultiEdit `edits[].new_string`, NotebookEdit's `new_source` (review STA-5).
fn written(c: &ToolCall) -> String {
    let s = |v: &serde_json::Value, k: &str| v.get(k).and_then(|v| v.as_str()).map(str::to_string);
    match c.name.as_str() {
        "MultiEdit" => c
            .input
            .get("edits")
            .and_then(|e| e.as_array())
            .map(|edits| {
                let parts: Vec<String> = edits.iter().filter_map(|e| s(e, "new_string")).collect();
                parts.join("\n")
            })
            .unwrap_or_default(),
        "NotebookEdit" => s(&c.input, "new_source").unwrap_or_default(),
        _ => s(&c.input, "content")
            .filter(|t| !t.is_empty())
            .or_else(|| s(&c.input, "new_string"))
            .unwrap_or_default(),
    }
}

/// Finds secrets, one finding per rule, turn and place.
#[derive(Debug, Default)]
pub struct SecretsWatch {
    seen: HashSet<(&'static str, u32, &'static str)>,
    /// The name of each call still waiting for its result (bounded: the oldest go first;
    /// it forgot them all at 5,000, review FOL-20).
    calls: BoundedMap<String>,
}

impl SecretsWatch {
    fn scan(
        &mut self,
        e: &Event,
        text: &str,
        where_: &'static str,
        call_id: Option<String>,
        tokens: bool,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        for span in find(text, tokens) {
            if !self.seen.insert((span.rule, e.turn, where_)) {
                continue;
            }
            let level = if span.rule == "random-token" {
                FindingLevel::Caution
            } else {
                FindingLevel::Danger
            };
            let finding = Finding {
                kind: FindingKind::Secret,
                level,
                text: format!("{} in {} (turn {})", name(span.rule), place(where_), e.turn),
                detail: "It is in the log and the archive: rotate it, and export with --redact."
                    .into(),
                call_id: call_id.clone(),
            };
            out.push(Event {
                body: EventBody::Finding(finding),
                ..e.clone()
            });
        }
        out
    }

    /// Findings for the secrets among `events`.
    pub fn feed(&mut self, events: &[Event]) -> Vec<Event> {
        let mut out = Vec::new();
        for e in events {
            match &e.body {
                EventBody::UserPrompt(p) => {
                    out.extend(self.scan(e, &p.text, "prompt", e.uuid.clone(), true))
                }
                EventBody::ToolCall(c) => {
                    self.calls.insert(&c.id, c.name.clone());
                    let s = |k: &str| {
                        c.input
                            .get(k)
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                    };
                    if c.name == "Bash" {
                        let command = s("command").unwrap_or("").to_string();
                        out.extend(self.scan(e, &command, "command", Some(c.id.clone()), true));
                    } else if EDITS.contains(&c.name.as_str()) {
                        let body = written(c);
                        out.extend(self.scan(e, &body, "file", Some(c.id.clone()), true));
                    }
                }
                EventBody::ToolResult(r) if !r.content.is_empty() => {
                    // A text of at most OUTPUT_MAX bytes has at most that many characters
                    let end = if r.content.len() <= OUTPUT_MAX {
                        r.content.len()
                    } else {
                        r.content
                            .char_indices()
                            .nth(OUTPUT_MAX)
                            .map_or(r.content.len(), |(i, _)| i)
                    };
                    let text = &r.content[..end];
                    let call = self.calls.remove(&r.tool_use_id);
                    // Read output is the file; Write and Edit echo what the call already had
                    let where_ = match call.as_deref() {
                        Some("Read") => "file",
                        Some(name) if EDITS.contains(&name) => continue,
                        _ => "output",
                    };
                    let tokens = !HASH_LINE.is_match(text);
                    out.extend(self.scan(e, text, where_, Some(r.tool_use_id.clone()), tokens));
                }
                _ => {}
            }
        }
        out
    }
}
