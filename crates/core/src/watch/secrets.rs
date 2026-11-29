//! Secrets that reached the session log (port of the reference's `watch/secrets.py`).
//!
//! A token printed by a command, read from a `.env`, written into a file or pasted in a
//! prompt is now in Claude Code's log and in the archive. Say so as it happens, naming
//! the kind and the place, never the value.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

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

/// Finds secrets, one finding per rule, turn and place.
#[derive(Debug, Default)]
pub struct SecretsWatch {
    seen: HashSet<(&'static str, u32, &'static str)>,
    calls: HashMap<String, ToolCall>,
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
                    self.calls.insert(c.id.clone(), c.clone());
                    let s = |k: &str| {
                        c.input
                            .get(k)
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                    };
                    if c.name == "Bash" {
                        let command = s("command").unwrap_or("").to_string();
                        out.extend(self.scan(e, &command, "command", Some(c.id.clone()), true));
                    } else if ["Write", "Edit", "MultiEdit"].contains(&c.name.as_str()) {
                        let body = s("content").or(s("new_string")).unwrap_or("").to_string();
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
                    let where_ = match call.as_ref().map(|c| c.name.as_str()) {
                        Some("Read") => "file",
                        Some("Write" | "Edit" | "MultiEdit") => continue,
                        _ => "output",
                    };
                    let tokens = !HASH_LINE.is_match(text);
                    out.extend(self.scan(e, text, where_, Some(r.tool_use_id.clone()), tokens));
                }
                _ => {}
            }
        }
        if self.calls.len() > 5000 {
            self.calls.clear();
        }
        out
    }
}
