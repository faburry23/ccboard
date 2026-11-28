//! JSON export: the parsed events, for analysis (not the raw log).
//!
//! `{"format": "ccboard-events/1", "session": {...}, "exported_at": ..., "only": ...,
//! "events": [...]}`. Events are in log order, in the wire form of PLAN Appendix A;
//! results point to their call by `tool_use_id` and carry `diffs` for file changes
//! instead of the raw tool data, which can hold whole files. Nothing is truncated.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::Options;
use super::transcript::Transcript;
use crate::model::{Event, EventBody, ToolCall};
use crate::state::diff::{diffs_for, is_file_change};

/// The format's name and version.
pub const FORMAT: &str = "ccboard-events/1";

fn keep(e: &Event, only: Option<&str>, thinking: bool, calls: &HashMap<String, ToolCall>) -> bool {
    if matches!(e.body, EventBody::Thinking(_)) && !thinking {
        return false;
    }
    let Some(only) = only else { return true };
    if only == "conversation" {
        return matches!(
            e.body,
            EventBody::UserPrompt(_)
                | EventBody::AssistantText(_)
                | EventBody::Thinking(_)
                | EventBody::Notice(_)
                | EventBody::Compaction(_)
                | EventBody::TodoUpdate(_)
        );
    }
    let (call, result) = match &e.body {
        EventBody::ToolCall(c) => (Some(c), None),
        EventBody::ToolResult(r) => (calls.get(&r.tool_use_id), Some(r)),
        _ => (None, None),
    };
    let Some(call) = call else {
        return matches!(e.body, EventBody::UserPrompt(_));
    }; // prompts mark the turns
    if only == "diffs" {
        return match result {
            Some(r) => is_file_change(call, Some(r)),
            None => call.name != "Bash" && is_file_change(call, None),
        };
    }
    call.name == "Bash" || !is_file_change(call, None) // commands
}

fn event(e: &Event, calls: &HashMap<String, ToolCall>) -> Value {
    let mut value = serde_json::to_value(e).unwrap_or(Value::Null);
    if let EventBody::ToolResult(r) = &e.body
        && let Some(obj) = value.as_object_mut()
    {
        obj.remove("data");
        if let Some(call) = calls
            .get(&r.tool_use_id)
            .filter(|c| is_file_change(c, Some(r)))
        {
            obj.insert(
                "diffs".into(),
                serde_json::to_value(diffs_for(call, Some(r))).unwrap_or(Value::Null),
            );
        }
    }
    value
}

/// The JSON export.
pub fn render(t: &Transcript, o: &Options) -> String {
    let calls: HashMap<String, ToolCall> = t
        .events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::ToolCall(c) => Some((c.id.clone(), c.clone())),
            _ => None,
        })
        .collect();
    let events: Vec<Value> = t
        .events
        .iter()
        .filter(|e| keep(e, o.only.as_deref(), o.thinking, &calls))
        .map(|e| event(e, &calls))
        .collect();
    let mut session = serde_json::to_value(&t.meta).unwrap_or(json!({}));
    session["log"] = json!(t.path);
    let doc = json!({
        "format": FORMAT,
        "session": session,
        "exported_at": super::now_iso(),
        "only": o.only,
        "events": events,
    });
    serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n"
}
