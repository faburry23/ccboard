//! Everything that needed (or needs) the user, by kind: denials, failed commands, tool
//! errors, API errors, interruptions, compactions, findings; plus one entry for log
//! format drift from the adapter's Skipped counters (port of the errors pane).

use std::collections::HashMap;

use serde::Serialize;

use super::keyed::Keyed;
use super::status::{CallStatus, result_status};
use super::{Delta, MAX_ENTRIES, Slice, removed, set, upsert};
use crate::adapter::Skipped;
use crate::model::{Event, EventBody, FindingKind, FindingLevel, ToolCall};

/// Bytes of a failed call's output an entry keeps: the commands pane's Full view and the
/// log have the rest (review STA-7).
pub const DETAIL_MAX: usize = 16 * 1024;
/// Lines kept from the start and from the end of a failed call's output.
const HEAD_LINES: usize = 20;
const TAIL_LINES: usize = 40;

/// The first [`HEAD_LINES`] and last [`TAIL_LINES`] lines, within [`DETAIL_MAX`] bytes
/// (half from each end), with a "…" line where some were left out.
pub fn bounded(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut kept = if lines.len() > HEAD_LINES + TAIL_LINES {
        let gone = lines.len() - HEAD_LINES - TAIL_LINES;
        format!(
            "{}\n… {gone} lines …\n{}",
            lines[..HEAD_LINES].join("\n"),
            lines[lines.len() - TAIL_LINES..].join("\n")
        )
    } else {
        text.to_string()
    };
    if kept.len() > DETAIL_MAX {
        let half = (DETAIL_MAX - 8) / 2;
        let mut head = half;
        while !kept.is_char_boundary(head) {
            head -= 1;
        }
        let mut tail = kept.len() - half;
        while !kept.is_char_boundary(tail) {
            tail += 1;
        }
        kept = format!("{}\n…\n{}", &kept[..head], &kept[tail..]);
    }
    kept
}

/// One thing that needed the user.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ErrorEntry {
    /// The entry's number in the session, from 0: its key (several entries can share a
    /// log line: a finding and a failed result, two secrets in one output).
    pub id: u64,
    /// `denied`, `failed`, `tool-error`, `api-error`, `interrupted`, `compacted`,
    /// `danger`, `caution`, `secret`, `claim`, `loop`.
    pub kind: String,
    /// The turn.
    pub turn: u32,
    /// The log line.
    pub seq: u64,
    /// One line.
    pub title: String,
    /// More detail (a command's output, the error text), bounded by [`bounded`].
    pub detail: String,
    /// The call it is about.
    pub call_id: Option<String>,
}

/// The errors slice: a keyed list capped at [`MAX_ENTRIES`] like calls and findings, so a
/// new entry is one small `upsert`, not the whole slice again (review.md B.3). The board
/// counts entries per kind from the entries it holds.
#[derive(Debug, Serialize)]
pub struct Errors {
    entries: Keyed<ErrorEntry>,
    /// Entries dropped to stay under [`MAX_ENTRIES`] since the session started.
    dropped: u64,
    /// "N unknown shapes in this log (...)", empty when the log is fully understood.
    pub drift: String,
    /// What is wrong with the user's rules file, empty when nothing is (step 6.1).
    pub rules: String,
    /// Calls waiting for their result: their name and title only, and their turn.
    #[serde(skip)]
    calls: HashMap<String, (ToolCall, u32)>,
    #[serde(skip)]
    next: u64,
}

impl Default for Errors {
    fn default() -> Self {
        Self {
            entries: Keyed::new(MAX_ENTRIES),
            dropped: 0,
            drift: String::new(),
            rules: String::new(),
            calls: HashMap::new(),
            next: 0,
        }
    }
}

impl Errors {
    /// Every entry kept, oldest first.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &ErrorEntry> {
        self.entries.values()
    }

    /// Entries dropped to stay under the cap, since the session started.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Calls kept while they wait for their result (tests).
    pub fn pending(&self) -> usize {
        self.calls.len()
    }

    /// The drift entry changed.
    pub fn set_drift(&mut self, skipped: &Skipped) -> Vec<Delta> {
        let drift = skipped.summary(4);
        if drift == self.drift {
            return Vec::new();
        }
        self.drift = drift;
        vec![set(Self::NAME, &*self)]
    }

    /// The rules-file entry changed.
    pub fn set_rules(&mut self, problem: Option<&str>) -> Vec<Delta> {
        let problem = problem.unwrap_or_default();
        if problem == self.rules {
            return Vec::new();
        }
        self.rules = problem.to_string();
        vec![set(Self::NAME, &*self)]
    }

    fn add(
        &mut self,
        event: &Event,
        kind: &str,
        title: String,
        detail: String,
        call_id: Option<String>,
    ) -> Vec<Delta> {
        let entry = ErrorEntry {
            id: self.next,
            kind: kind.to_string(),
            turn: event.turn,
            seq: event.seq,
            title,
            detail,
            call_id,
        };
        self.next += 1;
        let key = entry.id.to_string();
        let gone = self.entries.push(&key, entry.clone());
        self.dropped = self.entries.dropped();
        let mut out = removed(Self::NAME, gone, self.dropped);
        out.push(upsert(Self::NAME, key, &entry));
        out
    }

    fn result(&mut self, event: &Event, r: &crate::model::ToolResult) -> Vec<Delta> {
        let call = self.calls.remove(&r.tool_use_id).map(|(c, _)| c);
        let status = result_status(Some(r));
        if !matches!(
            status,
            CallStatus::Error | CallStatus::Denied | CallStatus::Interrupted
        ) {
            return Vec::new();
        }
        let title = match &call {
            None => "(call not seen)".to_string(),
            Some(c) => c.summary.clone(),
        };
        let kind = match status {
            CallStatus::Denied => "denied",
            CallStatus::Interrupted => "interrupted",
            _ if call.as_ref().is_some_and(|c| c.name == "Bash") => "failed",
            _ => "tool-error",
        };
        let extra = r
            .exit_code
            .map(|c| format!(" (exit {c})"))
            .unwrap_or_default();
        self.add(
            event,
            kind,
            title + &extra,
            bounded(&r.content),
            Some(r.tool_use_id.clone()),
        )
    }
}

impl Slice for Errors {
    const NAME: &'static str = "errors";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) => {
                self.calls
                    .insert(c.id.clone(), (super::slim(c), event.turn));
                Vec::new()
            }
            EventBody::UserPrompt(_) => {
                self.calls
                    .retain(|_, (_, t)| super::still_pending(*t, event.turn));
                Vec::new()
            }
            EventBody::ToolResult(r) => self.result(event, r),
            EventBody::AssistantText(t) if t.is_error => {
                let first = super::first_line(&t.text);
                let title = if first.is_empty() {
                    "API error".to_string()
                } else {
                    first
                };
                self.add(event, "api-error", title, t.text.clone(), None)
            }
            EventBody::Notice(n) if n.kind == "interrupt" || n.kind == "interrupted" => {
                self.add(event, "interrupted", n.text.clone(), String::new(), None)
            }
            // the prompt's reminder of a finding already listed (review STA-15)
            EventBody::Finding(f) if f.text == crate::model::AWAITING_APPROVAL => Vec::new(),
            EventBody::Finding(f) => {
                let kind = match (f.kind, f.level) {
                    (FindingKind::Danger, FindingLevel::Caution) => "caution",
                    (FindingKind::Danger, _) => "danger",
                    (FindingKind::Secret, _) => "secret",
                    (FindingKind::Claim, _) => "claim",
                    (FindingKind::Loop, _) => "loop",
                };
                self.add(
                    event,
                    kind,
                    f.text.clone(),
                    f.detail.clone(),
                    f.call_id.clone(),
                )
            }
            EventBody::Compaction(c) => {
                let title = format!(
                    "conversation compacted ({})",
                    c.trigger.as_deref().unwrap_or("manual")
                );
                let n = |t: Option<u64>| t.map_or("?".to_string(), |t| t.to_string());
                let detail = format!("{} → {} tokens", n(c.pre_tokens), n(c.post_tokens));
                self.add(event, "compacted", title, detail, None)
            }
            _ => Vec::new(),
        }
    }
}
