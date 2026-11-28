//! What Claude is waiting on the user for: an AskUserQuestion without an answer, a
//! risky call awaiting approval; and the last answers. The permission prompt and
//! dialogs come from the live status, not from here.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use super::{Delta, Slice, set};
use crate::model::{Event, EventBody, Finding, FindingKind};

/// The tool Claude asks with.
pub const TOOL: &str = "AskUserQuestion";

/// An open question call.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpenQuestion {
    /// The call id.
    pub call_id: String,
    /// The turn.
    pub turn: u32,
    /// The questions as Claude wrote them: header, question, multiSelect, options.
    pub questions: Vec<Value>,
}

/// The questions slice.
#[derive(Debug, Default, Serialize)]
pub struct Questions {
    /// Questions without an answer, oldest first.
    pub open: Vec<OpenQuestion>,
    /// The last answers: (question, answer).
    pub answered: Vec<(String, String)>,
    /// Danger findings about calls that have no result yet, by call id.
    pub risks: BTreeMap<String, Finding>,
}

impl Slice for Questions {
    const NAME: &'static str = "questions";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) if c.name == TOOL => {
                let qs = c
                    .input
                    .get("questions")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                self.open.push(OpenQuestion {
                    call_id: c.id.clone(),
                    turn: event.turn,
                    questions: qs.into_iter().filter(Value::is_object).collect(),
                });
            }
            EventBody::ToolResult(r) => {
                let risk = self.risks.remove(&r.tool_use_id).is_some();
                let Some(i) = self.open.iter().position(|q| q.call_id == r.tool_use_id) else {
                    return if risk {
                        vec![set(Self::NAME, &*self)]
                    } else {
                        Vec::new()
                    };
                };
                self.open.remove(i);
                if let Some(Value::Object(answers)) = r.data.get("answers") {
                    self.answered = answers
                        .iter()
                        .map(|(k, v)| (k.clone(), display(v)))
                        .collect();
                } else if r.is_error || r.interrupted {
                    self.answered.clear();
                }
            }
            EventBody::Finding(f) if f.kind == FindingKind::Danger && f.call_id.is_some() => {
                let id = f.call_id.clone().unwrap_or_default();
                if self.risks.contains_key(&id) && f.text != "awaiting your approval" {
                    return Vec::new();
                }
                self.risks.insert(id, f.clone());
            }
            EventBody::UserPrompt(_) => {
                if self.open.is_empty() && self.risks.is_empty() {
                    return Vec::new();
                }
                self.open.clear(); // a new prompt: whatever was asked is answered or dropped
                self.risks.clear();
            }
            _ => return Vec::new(),
        }
        vec![set(Self::NAME, &*self)]
    }
}

fn display(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
