//! Where each turn's time went: tools by kind, the model (the rest), and the wait for
//! the next prompt (port of the reference's `timing.py` and timeline pane).

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use super::{Delta, Slice, upsert};
use crate::adapter::claude::time::parse_ms;
use crate::model::{Event, EventBody};

/// A longer gap before the next prompt is a break, not waiting.
pub const WAIT_CAP_MS: u64 = 30 * 60 * 1000;

/// The kind of time a tool takes.
pub fn tool_kind(tool: &str) -> &'static str {
    match tool {
        "Bash" => "bash",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edit",
        "Read" | "Grep" | "Glob" => "read",
        "WebFetch" | "WebSearch" => "web",
        _ => "other",
    }
}

/// One turn's time.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TurnTime {
    /// The turn.
    pub turn: u32,
    /// Milliseconds since 1970 of the prompt.
    pub start_ms: i64,
    /// Milliseconds since 1970 of the turn's last event.
    pub end_ms: i64,
    /// Milliseconds per kind: `model`, `bash`, `edit`, `read`, `web`, `other`.
    pub by_kind: BTreeMap<String, u64>,
    /// Milliseconds from the turn's end to the next prompt (capped at 30 minutes).
    pub waiting_ms: u64,
    #[serde(skip)]
    tools: BTreeMap<String, u64>,
}

impl TurnTime {
    fn refresh(&mut self) {
        let total = (self.end_ms - self.start_ms).max(0) as u64;
        let tools: u64 = self.tools.values().sum();
        self.by_kind = self.tools.clone();
        self.by_kind
            .insert("model".into(), total.saturating_sub(tools));
    }
}

/// The timing slice.
#[derive(Debug, Default, Serialize)]
pub struct Timing {
    turns: BTreeMap<u32, TurnTime>,
    #[serde(skip)]
    calls: HashMap<String, (&'static str, i64)>,
}

impl Timing {
    /// One turn's time.
    pub fn get(&self, turn: u32) -> Option<&TurnTime> {
        self.turns.get(&turn)
    }
}

impl Slice for Timing {
    const NAME: &'static str = "timing";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        let Some(t) = event.ts.as_deref().and_then(parse_ms) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if matches!(event.body, EventBody::UserPrompt(_)) {
            if let Some(last) = self.turns.values_mut().next_back() {
                last.waiting_ms = ((t - last.end_ms).max(0) as u64).min(WAIT_CAP_MS);
                out.push(upsert(Self::NAME, last.turn, &*last));
            }
            let turn = TurnTime {
                turn: event.turn,
                start_ms: t,
                end_ms: t,
                ..TurnTime::default()
            };
            out.push(upsert(Self::NAME, event.turn, &turn));
            self.turns.insert(event.turn, turn);
            self.calls.clear();
            return out;
        }
        let Some(cur) = self.turns.values_mut().next_back() else {
            return out;
        };
        cur.end_ms = cur.end_ms.max(t);
        match &event.body {
            EventBody::ToolCall(c) => {
                self.calls.insert(c.id.clone(), (tool_kind(&c.name), t));
            }
            EventBody::ToolResult(r) => {
                if let Some((kind, start)) = self.calls.remove(&r.tool_use_id) {
                    *cur.tools.entry(kind.to_string()).or_default() += (t - start).max(0) as u64;
                }
            }
            _ => {}
        }
        cur.refresh();
        out.push(upsert(Self::NAME, cur.turn, &*cur));
        out
    }
}
