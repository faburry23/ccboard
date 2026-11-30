//! `user` and `attachment` lines: prompts, meta text, slash commands, task
//! notifications, compaction summaries, queued prompts (LOG_FORMAT §4).

use serde_json::Value;

use super::text::{block_type, count_images, opt_str, tag, text_of, truthy};
use super::{ClaudeAdapter, Envelope, background, context, todo};
use crate::model::{Event, EventBody, Notice, UserPrompt};

/// Block types seen in user lines; anything else is counted as possible drift.
const USER_BLOCKS: [&str; 3] = ["text", "image", "tool_result"];

impl ClaudeAdapter {
    pub(super) fn user(&mut self, d: &Value) -> Vec<Event> {
        let env = self.envelope(d);
        let content = d.get("message").and_then(|m| m.get("content"));
        if truthy(d, "isCompactSummary") {
            return vec![notice(&env, "compact_summary", text_of(content))];
        }
        if let Some(Value::Array(blocks)) = content {
            for b in blocks.iter().filter(|b| b.is_object()) {
                let kind = block_type(b);
                if !kind.is_some_and(|k| USER_BLOCKS.contains(&k)) {
                    self.skipped
                        .note(&format!("block:{}", kind.unwrap_or("None")), b);
                }
            }
            if blocks.iter().any(|b| block_type(b) == Some("tool_result")) {
                let results = blocks
                    .iter()
                    .filter(|b| block_type(b) == Some("tool_result"));
                return results.flat_map(|b| self.result(b, d)).collect();
            }
        }
        if truthy(d, "isMeta") {
            return Vec::new();
        }
        self.classify(env, &text_of(content), count_images(content), false)
    }

    pub(super) fn attachment(&mut self, d: &Value) -> Vec<Event> {
        // A prompt typed while Claude works is a queued_command attachment, not a user
        // line (task notifications can arrive this way too).
        let a = d.get("attachment").cloned().unwrap_or(Value::Null);
        let prompt = a.get("prompt").and_then(Value::as_str);
        match (a.get("type").and_then(Value::as_str), prompt) {
            (Some("queued_command"), Some(prompt)) => {
                let mut env = self.envelope(d);
                if env.ts.is_none() {
                    env.ts = opt_str(&a, "timestamp");
                }
                self.classify(env, prompt, 0, true)
            }
            (Some("hook_success"), _) => match a.get("content").and_then(Value::as_str) {
                Some(text) if todo::is_carried(text) => {
                    let update = todo::carried(text);
                    vec![self.envelope(d).event(EventBody::TodoUpdate(update))]
                }
                _ => Vec::new(),
            },
            (Some(kind), _) => match context::from_attachment(kind, &a) {
                Some(info) => vec![self.envelope(d).event(EventBody::ContextInfo(info))],
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Text from a user: a slash command, its output, a task notification, an
    /// interruption, or a real prompt (which starts a new turn).
    pub(super) fn classify(
        &mut self,
        mut env: Envelope,
        text: &str,
        images: u32,
        queued: bool,
    ) -> Vec<Event> {
        let stripped = text.trim_start();
        if stripped.starts_with("<command-name>") {
            let name = tag(stripped, "command-name").unwrap_or_default();
            let args = tag(stripped, "command-args").unwrap_or_default();
            return vec![notice(
                &env,
                "command",
                format!("{name} {args}").trim().to_string(),
            )];
        }
        if stripped.starts_with("<local-command-stdout>") {
            let output = tag(stripped, "local-command-stdout").unwrap_or_default();
            return vec![notice(&env, "command_output", output)];
        }
        if stripped.starts_with("<local-command-caveat>") {
            return Vec::new();
        }
        if stripped.starts_with("<task-notification>") {
            let summary = tag(stripped, "summary").or_else(|| tag(stripped, "status"));
            let summary = summary.unwrap_or_default();
            let mut out = vec![notice(&env, "task_notification", summary.clone())];
            if let Some(news) = background::from_notification(stripped, &summary) {
                out.push(env.event(EventBody::BackgroundEvent(news)));
            }
            return out;
        }
        if stripped.starts_with("[Request interrupted by user") {
            let text = stripped.trim_matches(|c| c == '[' || c == ']');
            return vec![notice(&env, "interrupt", text.to_string())];
        }
        if stripped.is_empty() && images == 0 {
            return Vec::new();
        }
        self.meta.turns += 1;
        env.turn = self.meta.turns;
        let prompt = UserPrompt {
            text: text.to_string(),
            queued,
            images,
        };
        vec![env.event(EventBody::UserPrompt(prompt))]
    }
}

fn notice(env: &Envelope, kind: &str, text: String) -> Event {
    env.event(EventBody::Notice(Notice {
        kind: kind.to_string(),
        text,
    }))
}
