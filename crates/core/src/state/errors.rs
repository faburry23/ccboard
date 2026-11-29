//! Everything that needed (or needs) the user, by kind: denials, failed commands, tool
//! errors, API errors, interruptions, compactions, findings; plus one entry for log
//! format drift from the adapter's Skipped counters (port of the errors pane).

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use super::status::{CallStatus, result_status};
use super::{Delta, Slice, set};
use crate::adapter::Skipped;
use crate::model::{Event, EventBody, FindingKind, FindingLevel, ToolCall};

/// One thing that needed the user.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ErrorEntry {
    /// `denied`, `failed`, `tool-error`, `api-error`, `interrupted`, `compacted`,
    /// `danger`, `caution`, `secret`, `claim`.
    pub kind: String,
    /// The turn.
    pub turn: u32,
    /// The log line.
    pub seq: u64,
    /// One line.
    pub title: String,
    /// More detail (a command's output, the error text).
    pub detail: String,
    /// The call it is about.
    pub call_id: Option<String>,
}

/// The errors slice.
#[derive(Debug, Default, Serialize)]
pub struct Errors {
    entries: Vec<ErrorEntry>,
    /// Entries per kind.
    pub counts: BTreeMap<String, u32>,
    /// "N unknown shapes in this log (...)", empty when the log is fully understood.
    pub drift: String,
    /// What is wrong with the user's rules file, empty when nothing is (step 6.1).
    pub rules: String,
    #[serde(skip)]
    calls: HashMap<String, ToolCall>,
}

impl Errors {
    /// Every entry, oldest first.
    pub fn all(&self) -> &[ErrorEntry] {
        &self.entries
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
            kind: kind.to_string(),
            turn: event.turn,
            seq: event.seq,
            title,
            detail,
            call_id,
        };
        *self.counts.entry(kind.to_string()).or_default() += 1;
        self.entries.push(entry);
        // the whole slice: the counts change with every entry (errors are few)
        vec![set(Self::NAME, &*self)]
    }

    fn result(&mut self, event: &Event, r: &crate::model::ToolResult) -> Vec<Delta> {
        let call = self.calls.remove(&r.tool_use_id);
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
            r.content.clone(),
            Some(r.tool_use_id.clone()),
        )
    }
}

impl Slice for Errors {
    const NAME: &'static str = "errors";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) => {
                self.calls.insert(c.id.clone(), c.clone());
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
            EventBody::Finding(f) => {
                let kind = match (f.kind, f.level) {
                    (FindingKind::Danger, FindingLevel::Caution) => "caution",
                    (FindingKind::Danger, _) => "danger",
                    (FindingKind::Secret, _) => "secret",
                    (FindingKind::Claim, _) => "claim",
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
