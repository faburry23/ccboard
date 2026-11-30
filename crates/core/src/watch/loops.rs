//! Loops (phase 9.2e): Claude going round in circles inside a turn. Three rules, each
//! reported once per turn (not once per repetition):
//! - the same command (whitespace squeezed) failed three times in a row;
//! - the same file edited five times with no command run between the edits;
//! - the same test command ran four times in the turn without one passing run.
//!
//! A heuristic, level Caution, shown in the errors and commands panes; it never notifies.

use std::collections::{HashMap, HashSet};

use crate::model::{Event, EventBody, Finding, FindingKind, FindingLevel, ToolResult};
use crate::state::testruns::{detect, parse_output};

/// Failures of the same command in a row that make a loop.
pub const SAME_FAILURES: u32 = 3;
/// Edits of one file with no command between them that make a loop.
pub const SAME_EDITS: u32 = 5;
/// Runs of one test command in a turn, none passing, that make a loop.
pub const TEST_RUNS: u32 = 4;

const CHANGERS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// A command with its runs of whitespace made one space.
fn squeeze(command: &str) -> String {
    command.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Watches each turn for the three loops.
#[derive(Debug, Default)]
pub struct LoopsWatch {
    turn: u32,
    /// Bash calls waiting for their result: (command, test framework).
    pending: HashMap<String, (String, Option<&'static str>)>,
    /// The command that failed last, and how many times in a row.
    failing: Option<(String, u32)>,
    /// Edits per file since the last command.
    edits: HashMap<String, u32>,
    /// Per test command this turn: (runs, any passed).
    tests: HashMap<String, (u32, bool)>,
    /// (turn, rule) already reported.
    reported: HashSet<(u32, &'static str)>,
}

impl LoopsWatch {
    fn new_turn(&mut self, turn: u32) {
        self.turn = turn;
        self.failing = None;
        self.edits.clear();
        self.tests.clear();
        self.pending.clear();
        self.reported.retain(|(t, _)| *t + 1 >= turn);
    }

    fn found(
        &mut self,
        rule: &'static str,
        e: &Event,
        call: &str,
        text: String,
        detail: String,
    ) -> Option<Event> {
        if !self.reported.insert((e.turn, rule)) {
            return None;
        }
        Some(Event {
            body: EventBody::Finding(Finding {
                kind: FindingKind::Loop,
                level: FindingLevel::Caution,
                text,
                detail,
                call_id: Some(call.to_string()),
            }),
            sidechain: false,
            ..e.clone()
        })
    }

    fn result(&mut self, e: &Event, r: &ToolResult) -> Vec<Event> {
        let Some((command, framework)) = self.pending.remove(&r.tool_use_id) else {
            return Vec::new();
        };
        let mut failed =
            r.is_error || (r.exit_code.is_some_and(|c| c != 0) && r.benign_nonzero.is_none());
        let mut out = Vec::new();
        // the same command failing, in a row
        if failed {
            let n = match &self.failing {
                Some((last, n)) if *last == command => n + 1,
                _ => 1,
            };
            self.failing = Some((command.clone(), n));
            if n == SAME_FAILURES {
                let text = format!("the same command failed {SAME_FAILURES} times");
                out.extend(self.found("failures", e, &r.tool_use_id, text, command.clone()));
            }
        } else {
            self.failing = None;
        }
        // the same test command, never passing this turn
        if let Some(fw) = framework {
            let run = parse_output(fw, &r.content);
            if run.parsed {
                failed = !run.ok();
            }
            let entry = self.tests.entry(command.clone()).or_default();
            entry.0 += 1;
            entry.1 |= !failed;
            if entry.0 >= TEST_RUNS && !entry.1 {
                let text = format!("the tests ran {TEST_RUNS} times and never passed");
                out.extend(self.found("tests", e, &r.tool_use_id, text, command));
            }
        }
        out
    }

    /// Loop findings for these events.
    pub fn feed(&mut self, events: &[Event]) -> Vec<Event> {
        let mut out = Vec::new();
        for e in events {
            match &e.body {
                EventBody::UserPrompt(_) => self.new_turn(e.turn),
                EventBody::ToolCall(c) if !e.sidechain && c.name == "Bash" => {
                    let command = squeeze(
                        c.input
                            .get("command")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                    );
                    self.edits.clear(); // a command ran between the edits
                    let framework = detect(&command);
                    self.pending.insert(c.id.clone(), (command, framework));
                }
                EventBody::ToolCall(c) if !e.sidechain && CHANGERS.contains(&c.name.as_str()) => {
                    let path = ["file_path", "notebook_path"]
                        .iter()
                        .find_map(|k| c.input.get(*k).and_then(|v| v.as_str()))
                        .unwrap_or("")
                        .to_string();
                    if path.is_empty() {
                        continue;
                    }
                    let n = self.edits.entry(path.clone()).or_default();
                    *n += 1;
                    if *n == SAME_EDITS {
                        let name = std::path::Path::new(&path)
                            .file_name()
                            .map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                        let text =
                            format!("{name} edited {SAME_EDITS} times without running anything");
                        out.extend(self.found("edits", e, &c.id, text, path));
                    }
                }
                EventBody::ToolResult(r) => out.extend(self.result(e, r)),
                _ => {}
            }
        }
        out
    }
}
