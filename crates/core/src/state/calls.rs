//! Tool calls paired with their results: status, duration, risk, summary, and the
//! head and tail of the output (the commands pane's data).

use serde::Serialize;

use super::keyed::Keyed;
use super::status::{CallStatus, result_status};
use super::{Delta, MAX_ENTRIES, Slice, removed, upsert};
use crate::model::{Event, EventBody, FindingKind, FindingLevel};

/// Command lines kept in the collapsed view.
pub const COMMAND_LINES: usize = 3;
/// Output lines kept from the start and from the end.
pub const OUTPUT_HEAD: usize = 3;
/// Output lines kept from the end.
pub const OUTPUT_TAIL: usize = 5;
/// Characters kept of one head or tail line; a longer one is cut, with a mark (9.7: the
/// lines were counted but not bounded, and 5,000 calls with an 11 KB line each kept
/// 57 MB; the full output is read from the log on demand).
pub const LINE_MAX: usize = 1_000;

/// One tool call and, once it arrived, what its result said.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CallEntry {
    /// The call id.
    pub id: String,
    /// The turn it belongs to.
    pub turn: u32,
    /// The log line of the call.
    pub seq: u64,
    /// The call's timestamp.
    pub ts: Option<String>,
    /// The tool.
    pub name: String,
    /// The one-line summary.
    pub summary: String,
    /// The full command (Bash only).
    pub command: Option<String>,
    /// How it ended, or that it is still running.
    pub status: CallStatus,
    /// Milliseconds from call to result.
    pub duration_ms: Option<u64>,
    /// Bash exit code, when known.
    pub exit_code: Option<i32>,
    /// A benign non-zero exit's note.
    pub note: Option<String>,
    /// The first lines of the output.
    pub output_head: Vec<String>,
    /// The last lines of the output.
    pub output_tail: Vec<String>,
    /// Lines in the whole output.
    pub output_lines: usize,
    /// Bytes in the whole output.
    pub output_bytes: usize,
    /// A head or tail line was longer than [`LINE_MAX`] and is kept cut; absent on the
    /// wire when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub output_cut: bool,
    /// Where Claude Code spilled the full output.
    pub spilled_path: Option<String>,
    /// From a subagent.
    pub sidechain: bool,
    /// The risk watcher's level for this call (danger beats caution).
    pub risk: Option<FindingLevel>,
    /// The result's log line.
    pub result_seq: Option<u64>,
    /// The loop watcher flagged it (phase 9.2e); absent on the wire when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub looped: bool,
}

/// Every call (the newest [`MAX_ENTRIES`]).
#[derive(Debug, Serialize)]
pub struct Calls {
    calls: Keyed<CallEntry>,
    /// Calls dropped to stay under [`MAX_ENTRIES`] since the session started.
    dropped: u64,
}

impl Default for Calls {
    fn default() -> Self {
        Self {
            calls: Keyed::new(MAX_ENTRIES),
            dropped: 0,
        }
    }
}

impl Calls {
    /// One call.
    pub fn get(&self, id: &str) -> Option<&CallEntry> {
        self.calls.get(id)
    }

    /// Every call, oldest first.
    pub fn all(&self) -> impl Iterator<Item = &CallEntry> {
        self.calls.values()
    }

    /// Calls still running from turns before `turn` will never get a result.
    fn mark_stale(&mut self, turn: u32) -> Vec<Delta> {
        let mut out = Vec::new();
        for (id, c) in self.calls.values_mut() {
            if c.status == CallStatus::Running && c.turn < turn {
                c.status = CallStatus::Stale;
                out.push(upsert(Self::NAME, id, &*c));
            }
        }
        out
    }
}

/// The first and last lines of an output, each at most [`LINE_MAX`] characters; the
/// count of lines; whether a line was cut.
fn head_tail(text: &str) -> (Vec<String>, Vec<String>, usize, bool) {
    let mut cut = false;
    let mut keep = |l: &&str| -> String {
        let mut chars = l.char_indices();
        match chars.nth(LINE_MAX) {
            Some((end, _)) => {
                cut = true;
                format!("{}…", &l[..end])
            }
            None => l.to_string(),
        }
    };
    let lines: Vec<&str> = text.lines().collect();
    let head: Vec<String> = lines.iter().take(OUTPUT_HEAD).map(&mut keep).collect();
    let from = lines.len().saturating_sub(OUTPUT_TAIL).max(head.len());
    let tail = lines[from..].iter().map(&mut keep).collect();
    (head, tail, lines.len(), cut)
}

impl Slice for Calls {
    const NAME: &'static str = "calls";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::UserPrompt(_) => self.mark_stale(event.turn),
            EventBody::ToolCall(c) => {
                let command = c
                    .input
                    .get("command")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let entry = CallEntry {
                    id: c.id.clone(),
                    turn: event.turn,
                    seq: event.seq,
                    ts: event.ts.clone(),
                    name: c.name.clone(),
                    summary: c.summary.clone(),
                    command: command.filter(|_| c.name == "Bash"),
                    sidechain: event.sidechain,
                    ..CallEntry::default()
                };
                let gone = self.calls.push(&c.id, entry.clone());
                self.dropped = self.calls.dropped();
                let mut out = removed(Self::NAME, gone, self.dropped);
                out.push(upsert(Self::NAME, &c.id, &entry));
                out
            }
            EventBody::ToolResult(r) => {
                let Some(c) = self.calls.get_mut(&r.tool_use_id) else {
                    return Vec::new();
                };
                let (head, tail, lines, cut) = head_tail(&r.content);
                c.status = result_status(Some(r));
                c.duration_ms = r.duration_ms;
                c.exit_code = r.exit_code;
                c.note = r.benign_nonzero.clone();
                (c.output_head, c.output_tail, c.output_lines, c.output_cut) =
                    (head, tail, lines, cut);
                c.output_bytes = r.content.len();
                c.spilled_path = r
                    .spilled_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned());
                c.result_seq = Some(event.seq);
                vec![upsert(Self::NAME, &r.tool_use_id, &*c)]
            }
            EventBody::Finding(f) if f.kind == FindingKind::Loop => {
                let Some(c) = f.call_id.as_ref().and_then(|id| self.calls.get_mut(id)) else {
                    return Vec::new();
                };
                c.looped = true;
                let id = c.id.clone();
                vec![upsert(Self::NAME, &id, &*c)]
            }
            EventBody::Finding(f) if f.kind == FindingKind::Danger => {
                let Some(id) = &f.call_id else {
                    return Vec::new();
                };
                let Some(c) = self.calls.get_mut(id) else {
                    return Vec::new();
                };
                if c.risk == Some(FindingLevel::Danger) {
                    return Vec::new(); // never downgrade
                }
                c.risk = Some(f.level);
                vec![upsert(Self::NAME, id, &*c)]
            }
            _ => Vec::new(),
        }
    }
}
