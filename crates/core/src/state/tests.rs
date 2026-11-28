//! Test runs found in Bash commands: framework, counts, failing names; the list of runs
//! is the trend.

use std::collections::HashMap;

use serde::Serialize;

use super::testruns::{TestRun, detect, parse_output};
use super::{Delta, Slice, upsert};
use crate::model::{Event, EventBody};

/// One test run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunEntry {
    /// The Bash call that ran it.
    pub call_id: String,
    /// The turn.
    pub turn: u32,
    /// The result's log line.
    pub seq: u64,
    /// The command's first line.
    pub command: String,
    /// The summary read from the output.
    #[serde(flatten)]
    pub run: TestRun,
    /// A summary was found and nothing failed.
    pub ok: bool,
    /// The command failed (when no summary was found, this is all there is).
    pub is_error: bool,
    /// Milliseconds the command took.
    pub duration_ms: Option<u64>,
}

/// The tests slice.
#[derive(Debug, Default, Serialize)]
pub struct Tests {
    runs: Vec<RunEntry>,
    #[serde(skip)]
    pending: HashMap<String, (String, &'static str)>,
}

impl Tests {
    /// Every run, oldest first.
    pub fn all(&self) -> &[RunEntry] {
        &self.runs
    }
}

impl Slice for Tests {
    const NAME: &'static str = "tests";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) if c.name == "Bash" => {
                let command = c
                    .input
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if let Some(framework) = detect(command) {
                    self.pending
                        .insert(c.id.clone(), (super::first_line(command), framework));
                }
                Vec::new()
            }
            EventBody::ToolResult(r) => {
                let Some((command, framework)) = self.pending.remove(&r.tool_use_id) else {
                    return Vec::new();
                };
                let run = parse_output(framework, &r.content);
                let entry = RunEntry {
                    call_id: r.tool_use_id.clone(),
                    turn: event.turn,
                    seq: event.seq,
                    command,
                    ok: run.ok(),
                    run,
                    is_error: r.is_error,
                    duration_ms: r.duration_ms,
                };
                self.runs.push(entry.clone());
                vec![upsert(Self::NAME, &entry.call_id, &entry)]
            }
            _ => Vec::new(),
        }
    }
}
