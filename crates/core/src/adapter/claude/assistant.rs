//! `assistant` lines: one content block per line (LOG_FORMAT §3).

use serde_json::{Map, Value};

use super::result::PendingCall;
use super::summary::call_summary;
use super::text::{block_type, str_of, truthy};
use super::{ClaudeAdapter, Envelope};
use crate::model::{AssistantText, Event, EventBody, Thinking, ToolCall};

/// Block types seen in real logs; anything else is counted as possible drift.
const ASSISTANT_BLOCKS: [&str; 4] = ["text", "thinking", "redacted_thinking", "tool_use"];

impl ClaudeAdapter {
    pub(super) fn assistant(&mut self, d: &Value) -> Vec<Event> {
        let env = self.envelope(d);
        let message = d.get("message").cloned().unwrap_or(Value::Null);
        // Text followed by tool calls has stop_reason "tool_use"; an answer has
        // end_turn or stop_sequence.
        let is_final = message.get("stop_reason").and_then(Value::as_str) != Some("tool_use");
        let model = str_of(&message, "model").to_string();
        let is_error = truthy(d, "isApiErrorMessage");
        let blocks = match message.get("content") {
            Some(Value::String(s)) => vec![serde_json::json!({"type": "text", "text": s})],
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        let mut out = Vec::new();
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
            Some(k) if ASSISTANT_BLOCKS.contains(&k) => None,
            _ => {
                self.skipped
                    .add(&format!("block:{}", kind.unwrap_or("None")));
                None
            }
        }
    }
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
