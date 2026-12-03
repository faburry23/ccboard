//! Every finding the watchers made (the newest [`MAX_ENTRIES`], like the other list
//! slices).

use serde::Serialize;

use super::keyed::Keyed;
use super::{Delta, MAX_ENTRIES, Slice, removed, upsert};
use crate::model::{Event, EventBody, Finding};

/// One finding with where it was made.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FindingEntry {
    /// The finding's number in the session, from 0: its key (findings share their
    /// event's log line, so the line cannot be the key).
    pub id: u64,
    /// The turn.
    pub turn: u32,
    /// The log line (findings share their event's).
    pub seq: u64,
    /// The finding.
    #[serde(flatten)]
    pub finding: Finding,
}

/// The findings slice.
#[derive(Debug, Serialize)]
pub struct Findings {
    findings: Keyed<FindingEntry>,
    /// Findings dropped to stay under [`MAX_ENTRIES`] since the session started.
    dropped: u64,
    #[serde(skip)]
    next: u64,
}

impl Default for Findings {
    fn default() -> Self {
        Self {
            findings: Keyed::new(MAX_ENTRIES),
            dropped: 0,
            next: 0,
        }
    }
}

impl Findings {
    /// Every finding, oldest first.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &FindingEntry> {
        self.findings.values()
    }
}

impl Slice for Findings {
    const NAME: &'static str = "findings";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        let EventBody::Finding(f) = &event.body else {
            return Vec::new();
        };
        // the prompt's reminder of a finding already listed (review STA-15)
        if f.text == crate::model::AWAITING_APPROVAL {
            return Vec::new();
        }
        let entry = FindingEntry {
            id: self.next,
            turn: event.turn,
            seq: event.seq,
            finding: f.clone(),
        };
        self.next += 1;
        let key = entry.id.to_string();
        let gone = self.findings.push(&key, entry.clone());
        self.dropped = self.findings.dropped();
        let mut out = removed(Self::NAME, gone, self.dropped);
        out.push(upsert(Self::NAME, key, &entry));
        out
    }
}
