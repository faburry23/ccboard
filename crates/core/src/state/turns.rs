//! One line per turn: prompt, start, end, duration, and counts of commands, edits,
//! errors, files, the last test run, findings and an estimated cost (port of the
//! reference's `turnstats.py`).

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use super::cost::{TokenSums, since_saved};
use super::diff::{diffs_for, is_file_change};
use super::status::{CallStatus, result_status};
use super::testruns::{detect, parse_output};
use super::{Delta, Slice, upsert};
use crate::adapter::claude::time::duration_ms;
use crate::model::{CostState, Event, EventBody, ToolCall};

/// Characters of a prompt the slice keeps: it goes out with every change of its turn,
/// and the messages pane has the whole text (review STA-6).
pub const PROMPT_MAX: usize = 8 * 1024;
/// Characters of the one-line preview.
pub const PREVIEW_MAX: usize = 300;

/// At most `max` characters: when there were more, the first `max - 1` and "…".
fn cut(text: &str, max: usize) -> String {
    if text.char_indices().nth(max).is_none() {
        return text.to_string();
    }
    let end = text
        .char_indices()
        .nth(max - 1)
        .map_or(text.len(), |(i, _)| i);
    format!("{}…", &text[..end])
}

/// Tools counted as edits.
pub const EDIT_TOOLS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// The numbers of one turn.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TurnStats {
    /// The turn number, from 1.
    pub turn: u32,
    /// The prompt as typed, its first [`PROMPT_MAX`] characters.
    pub prompt: String,
    /// The prompt on one line, its first [`PREVIEW_MAX`] characters.
    pub preview: String,
    /// The prompt's timestamp.
    pub start: Option<String>,
    /// The timestamp of the turn's latest call, result or answer.
    pub end: Option<String>,
    /// Milliseconds from start to end.
    pub duration_ms: Option<u64>,
    /// Bash commands.
    pub commands: u32,
    /// Bash commands that failed (a denial or interruption is not a failure).
    pub failed: u32,
    /// Edits and writes.
    pub edits: u32,
    /// Other tool calls.
    pub tools: u32,
    /// Results that were errors.
    pub errors: u32,
    /// Calls without a result yet.
    pub running: u32,
    /// Lines added and removed per file.
    pub files: BTreeMap<String, [u64; 2]>,
    /// The last test run: "12 passed", "3 failed" or "ran".
    pub tests: Option<String>,
    /// The last test run passed.
    pub tests_ok: Option<bool>,
    /// AskUserQuestion calls.
    pub questions: u32,
    /// Output tokens.
    pub output_tokens: u64,
    /// Findings about this turn.
    pub flags: u32,
    /// Estimated cost in US dollars at the session's own rates (none before the first
    /// saved total).
    pub cost_usd: Option<f64>,
    #[serde(skip)]
    usage: TokenSums,
}

/// Every turn.
#[derive(Debug, Default, Serialize)]
pub struct Turns {
    turns: BTreeMap<u32, TurnStats>,
    #[serde(skip)]
    state: Option<CostState>,
    #[serde(skip)]
    calls: HashMap<String, (ToolCall, u32)>,
}

impl Turns {
    /// The numbers of one turn.
    pub fn get(&self, turn: u32) -> Option<&TurnStats> {
        self.turns.get(&turn)
    }

    /// Every turn, oldest first.
    pub fn all(&self) -> impl Iterator<Item = &TurnStats> {
        self.turns.values()
    }

    /// Calls kept while they wait for their result (tests).
    pub fn pending(&self) -> usize {
        self.calls.len()
    }

    fn current(&self) -> Option<u32> {
        self.turns.keys().next_back().copied()
    }

    fn changed(&self, turn: u32) -> Vec<Delta> {
        self.turns
            .get(&turn)
            .map(|t| upsert(Self::NAME, turn, t))
            .into_iter()
            .collect()
    }

    fn reprice(&mut self) -> Vec<Delta> {
        let state = self.state.clone();
        let mut out = Vec::new();
        for t in self.turns.values_mut() {
            let cost = state
                .as_ref()
                .filter(|_| !t.usage.is_empty())
                .map(|s| since_saved(s, &t.usage));
            if cost != t.cost_usd {
                t.cost_usd = cost;
                out.push(upsert(Self::NAME, t.turn, &*t));
            }
        }
        out
    }

    fn result(&mut self, event: &Event, r: &crate::model::ToolResult) -> Option<u32> {
        let (call, turn) = self.calls.remove(&r.tool_use_id)?;
        let t = self.turns.get_mut(&turn)?;
        t.running = t.running.saturating_sub(1);
        if r.is_error {
            t.errors += 1;
            t.failed +=
                u32::from(call.name == "Bash" && result_status(Some(r)) == CallStatus::Error);
        } else if is_file_change(&call, Some(r)) {
            for d in diffs_for(&call, Some(r)) {
                let f = t.files.entry(normalize(&d.path)).or_default();
                f[0] += d.added();
                f[1] += d.removed();
            }
        }
        let command = call
            .input
            .get("command")
            .and_then(|c| c.as_str())
            .unwrap_or("");
        if let Some(framework) = detect(command).filter(|_| call.name == "Bash") {
            let run = parse_output(framework, &r.content);
            (t.tests_ok, t.tests) = if run.parsed {
                let label = if run.ok() {
                    format!("{} passed", run.passed)
                } else {
                    format!("{} failed", run.failed + run.errors)
                };
                (Some(run.ok()), Some(label))
            } else {
                (
                    Some(!r.is_error),
                    Some(if r.is_error { "failed" } else { "ran" }.to_string()),
                )
            };
        }
        extend_end(t, event);
        Some(turn)
    }

    fn other(&mut self, event: &Event, turn: u32) -> Option<u32> {
        let t = self.turns.get_mut(&turn)?;
        match &event.body {
            EventBody::ToolCall(c) => {
                match c.name.as_str() {
                    "Bash" => t.commands += 1,
                    n if EDIT_TOOLS.contains(&n) => t.edits += 1,
                    _ => t.tools += 1,
                }
                t.questions += u32::from(c.name == "AskUserQuestion");
                t.running += 1;
                // the input only where a result needs it: file counts, test runs
                let kept = if c.name == "Bash" || EDIT_TOOLS.contains(&c.name.as_str()) {
                    c.clone()
                } else {
                    super::slim(c)
                };
                self.calls.insert(c.id.clone(), (kept, turn));
            }
            EventBody::Usage(u) => {
                t.usage.add(u);
                t.output_tokens += u.output;
            }
            EventBody::AssistantText(_) => {}
            _ => return None,
        }
        extend_end(t, event);
        Some(turn)
    }
}

fn extend_end(t: &mut TurnStats, event: &Event) {
    let counts = matches!(
        event.body,
        EventBody::ToolCall(_) | EventBody::ToolResult(_) | EventBody::AssistantText(_)
    );
    if counts && event.ts.is_some() {
        t.end = event.ts.clone();
        t.duration_ms = duration_ms(t.start.as_deref(), t.end.as_deref());
    }
}

/// A path with `.` and `..` parts resolved, as the reference's `os.path.normpath`, and
/// with `/` between its parts ([`crate::paths::slash`]).
pub fn normalize(path: &str) -> String {
    let path = &crate::paths::slash(path);
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    match (absolute, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".into(),
        (false, false) => joined,
    }
}

impl Slice for Turns {
    const NAME: &'static str = "turns";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        let changed = match &event.body {
            EventBody::UserPrompt(p) => {
                // a call of an earlier turn with no result yet never will run on: the calls
                // slice marks it stale (review STA-11)
                let mut out = Vec::new();
                self.calls
                    .retain(|_, (_, t)| super::still_pending(*t, event.turn));
                for t in self.turns.values_mut().filter(|t| t.running > 0) {
                    t.running = 0;
                    out.push(upsert(Self::NAME, t.turn, &*t));
                }
                let stats = TurnStats {
                    turn: event.turn,
                    prompt: cut(&p.text, PROMPT_MAX),
                    preview: cut(&super::prompt_preview(&p.text), PREVIEW_MAX),
                    start: event.ts.clone(),
                    ..TurnStats::default()
                };
                self.turns.insert(event.turn, stats);
                out.extend(self.changed(event.turn));
                return out;
            }
            EventBody::CostState(c) => {
                self.state = Some(c.clone());
                return self.reprice();
            }
            EventBody::ToolResult(r) => self.result(event, r),
            EventBody::Finding(f) if f.text == crate::model::AWAITING_APPROVAL => None,
            EventBody::Finding(_) => {
                let turn = Some(event.turn)
                    .filter(|t| self.turns.contains_key(t))
                    .or(self.current());
                turn.and_then(|n| self.turns.get_mut(&n).map(|t| t.flags += 1).map(|_| n))
            }
            _ => self.current().and_then(|turn| self.other(event, turn)),
        };
        let Some(turn) = changed else {
            return Vec::new();
        };
        if matches!(event.body, EventBody::Usage(_)) && self.state.is_some() {
            let state = self.state.clone().unwrap();
            if let Some(t) = self.turns.get_mut(&turn) {
                t.cost_usd = Some(since_saved(&state, &t.usage));
            }
        }
        self.changed(turn)
    }
}
