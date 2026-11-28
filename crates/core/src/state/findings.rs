//! Every finding the watchers made.

use serde::Serialize;

use super::{Delta, Slice, upsert};
use crate::model::{Event, EventBody, Finding};

/// One finding with where it was made.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FindingEntry {
    /// The turn.
    pub turn: u32,
    /// The log line (findings share their event's).
    pub seq: u64,
    /// The finding.
    #[serde(flatten)]
    pub finding: Finding,
}

/// The findings slice.
#[derive(Debug, Default, Serialize)]
pub struct Findings {
    findings: Vec<FindingEntry>,
}

impl Findings {
    /// Every finding, oldest first.
    pub fn all(&self) -> &[FindingEntry] {
        &self.findings
    }
}

impl Slice for Findings {
    const NAME: &'static str = "findings";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        let EventBody::Finding(f) = &event.body else {
            return Vec::new();
        };
        let entry = FindingEntry {
            turn: event.turn,
            seq: event.seq,
            finding: f.clone(),
        };
        self.findings.push(entry.clone());
        vec![upsert(Self::NAME, self.findings.len() - 1, &entry)]
    }
}
