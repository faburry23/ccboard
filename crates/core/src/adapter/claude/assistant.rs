//! `assistant` lines: one content block per line (LOG_FORMAT §3).

use serde_json::{Map, Value};

use super::result::PendingCall;
use super::summary::call_summary;
use super::text::{block_type, str_of, truthy, u64_of};
use super::{ClaudeAdapter, Envelope};
use crate::model::{AssistantText, Event, EventBody, Notice, Thinking, ToolCall, Usage};

/// Block types seen in real logs; anything else is counted as possible drift.
const ASSISTANT_BLOCKS: [&str; 4] = ["text", "thinking", "redacted_thinking", "tool_use"];

impl ClaudeAdapter {
    pub(super) fn assistant(&mut self, d: &Value) -> Vec<Event> {
        let env = self.envelope(d);
        // read by reference: a Write's input can be megabytes (review ADP-8)
        let message = d.get("message").unwrap_or(&Value::Null);
        // Text followed by tool calls has stop_reason "tool_use"; an answer has
        // end_turn or stop_sequence.
        let is_final = message.get("stop_reason").and_then(Value::as_str) != Some("tool_use");
        let model = str_of(message, "model").to_string();
        let is_error = truthy(d, "isApiErrorMessage");
        let one_text;
        let blocks: &[Value] = match message.get("content") {
            Some(Value::String(s)) => {
                one_text = [serde_json::json!({"type": "text", "text": s})];
                &one_text
            }
            Some(Value::Array(a)) => a,
            _ => &[],
        };
        let mut out = Vec::new();
        if let Some(usage) = usage(d, message) {
            out.push(env.event(EventBody::Usage(usage)));
        }
        for block in blocks.iter().filter(|b| b.is_object()) {
            let text = AssistantText {
                text: String::new(),
                r#final: is_final,
                is_error,
                model: model.clone(),
            };
            if let Some(body) = self.assistant_block(block, &env, text) {
                out.push(env.event(body));
            }
        }
        out
    }

    fn assistant_block(
        &mut self,
        b: &Value,
        env: &Envelope,
        template: AssistantText,
    ) -> Option<EventBody> {
        let (ts, sidechain) = (&env.ts, env.sidechain);
        let kind = block_type(b);
        match kind {
            Some("text") if !str_of(b, "text").trim().is_empty() => {
                Some(EventBody::AssistantText(AssistantText {
                    text: str_of(b, "text").to_string(),
                    ..template
                }))
            }
            Some("thinking") if !str_of(b, "thinking").trim().is_empty() => {
                Some(EventBody::Thinking(Thinking {
                    text: str_of(b, "thinking").to_string(),
                }))
            }
            Some("tool_use") if !str_of(b, "id").is_empty() => {
                let call = tool_call(b);
                let pending = PendingCall {
                    call: call.clone(),
                    ts: ts.clone(),
                    sidechain,
                };
                self.calls.insert(&call.id, pending);
                Some(EventBody::ToolCall(call))
            }
            // a tool the API runs itself (the advisor, a web search): its name only, never
            // its input; its result is its own `<name>_tool_result` block, below
            // (LOG_FORMAT §3, owner's note 5)
            Some("server_tool_use") if !str_of(b, "name").is_empty() => {
                Some(EventBody::Notice(Notice {
                    kind: "server_tool".into(),
                    text: str_of(b, "name").to_string(),
                }))
            }
            // a server tool's result, by its block type: often encrypted, nothing to show
            Some(k) if k.ends_with("_tool_result") && k != "tool_result" => None,
            Some(k) if ASSISTANT_BLOCKS.contains(&k) => None,
            _ => {
                self.skipped
                    .note(&format!("block:{}", kind.unwrap_or("None")), b);
                None
            }
        }
    }
}

/// The message's token usage, counted once per API message (on its first line) and
/// never for API-error lines.
fn usage(d: &Value, message: &Value) -> Option<Usage> {
    let usage = message.get("usage").filter(|u| u.is_object())?;
    let first_line = matches!(d.get("apiBlockIndex"), None | Some(Value::Null))
        || d.get("apiBlockIndex").and_then(Value::as_u64) == Some(0);
    if !first_line || truthy(d, "isApiErrorMessage") {
        return None;
    }
    Some(Usage {
        input: u64_of(usage, "input_tokens"),
        output: u64_of(usage, "output_tokens"),
        cache_read: u64_of(usage, "cache_read_input_tokens"),
        cache_create: u64_of(usage, "cache_creation_input_tokens"),
        model: str_of(message, "model").to_string(),
    })
}

fn tool_call(b: &Value) -> ToolCall {
    let name = match str_of(b, "name") {
        "" => "?".to_string(),
        n => n.to_string(),
    };
    let input = match b.get("input") {
        Some(v @ Value::Object(_)) => v.clone(),
        _ => Value::Object(Map::new()),
    };
    let caller = match b.get("caller") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(v @ Value::Object(_)) => v.get("type").and_then(Value::as_str).map(str::to_string),
        _ => None,
    };
    ToolCall {
        summary: call_summary(&name, &input),
        id: str_of(b, "id").to_string(),
        name,
        input,
        caller,
    }
}
