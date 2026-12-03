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
        match a.get("type").and_then(Value::as_str) {
            Some("queued_command") => {
                let mut env = self.envelope(d);
                if env.ts.is_none() {
                    env.ts = opt_str(&a, "timestamp");
                }
                // a string, or a list of blocks when an image was pasted; anything else
                // is drift (review ADP-10)
                match a.get("prompt") {
                    Some(Value::String(prompt)) => self.classify(env, prompt, 0, true),
                    Some(blocks @ Value::Array(_)) => {
                        let text = text_of(Some(blocks));
                        self.classify(env, &text, count_images(Some(blocks)), true)
                    }
                    _ => {
                        self.skipped.note("attachment:queued_command", &a);
                        Vec::new()
                    }
                }
            }
            Some("hook_success") => match a.get("content").and_then(Value::as_str) {
                Some(text) if todo::is_carried(text) => {
                    let update = todo::carried(text);
                    vec![self.envelope(d).event(EventBody::TodoUpdate(update))]
                }
                _ => Vec::new(),
            },
            Some(kind) => match context::from_attachment(kind, &a) {
                Some(info) => vec![self.envelope(d).event(EventBody::ContextInfo(info))],
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Text from a user: a slash command or a bash-mode command (`! cmd`), its output, a
    /// task notification, an interruption, a system reminder, or a real prompt (which
    /// starts a new turn).
    pub(super) fn classify(
        &mut self,
        env: Envelope,
        text: &str,
        images: u32,
        queued: bool,
    ) -> Vec<Event> {
        // injected reminders before the text are not what the user typed (review ADP-2)
        let (reminders, text) = split_reminders(text);
        let mut out: Vec<Event> = reminders
            .into_iter()
            .map(|r| notice(&env, "system_reminder", r))
            .collect();
        out.extend(self.classify_text(env, text, images, queued));
        out
    }

    fn classify_text(
        &mut self,
        mut env: Envelope,
        text: &str,
        images: u32,
        queued: bool,
    ) -> Vec<Event> {
        let stripped = text.trim_start();
        // bash mode (`! cmd`) and a failed slash command's output (review ADP-2)
        if stripped.starts_with("<bash-input>") {
            let command = tag(stripped, "bash-input").unwrap_or_default();
            return vec![notice(&env, "command", format!("! {command}"))];
        }
        if stripped.starts_with("<bash-stdout>") || stripped.starts_with("<bash-stderr>") {
            let parts = [tag(stripped, "bash-stdout"), tag(stripped, "bash-stderr")];
            let output: Vec<String> = parts
                .into_iter()
                .flatten()
                .filter(|p| !p.is_empty())
                .collect();
            return vec![notice(&env, "command_output", output.join("\n"))];
        }
        if stripped.starts_with("<local-command-stderr>") {
            let output = tag(stripped, "local-command-stderr").unwrap_or_default();
            return vec![notice(&env, "command_output", output)];
        }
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
        // a subagent's prompt (its lines inline in the parent's log) is no turn of the
        // session (PLAN 7.1: a turn starts at each real user prompt; review ADP-6)
        if env.sidechain {
            return vec![notice(&env, "subagent_prompt", text.to_string())];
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

/// The `<system-reminder>` blocks a text starts with (their inner text), and the rest.
fn split_reminders(text: &str) -> (Vec<String>, &str) {
    const OPEN: &str = "<system-reminder>";
    const CLOSE: &str = "</system-reminder>";
    let mut reminders = Vec::new();
    let mut rest = text;
    while let Some(after) = rest.trim_start().strip_prefix(OPEN) {
        let Some(end) = after.find(CLOSE) else {
            break;
        };
        reminders.push(after[..end].trim().to_string());
        rest = &after[end + CLOSE.len()..];
    }
    if reminders.is_empty() {
        (reminders, text)
    } else {
        (reminders, rest.trim_start())
    }
}

fn notice(env: &Envelope, kind: &str, text: String) -> Event {
    env.event(EventBody::Notice(Notice {
        kind: kind.to_string(),
        text,
    }))
}
