//! Adapters turn log lines into events. There is one: Claude Code ([`claude`]).

pub mod claude;

use crate::model::{Event, SessionMeta};

/// Turns the lines of one session log into events.
pub trait Adapter {
    /// One log line in, events out. Never fails: what it does not understand is counted
    /// in [`Adapter::skipped`].
    fn feed(&mut self, line: &[u8]) -> Vec<Event>;
    /// What the adapter did not understand so far, by kind.
    fn skipped(&self) -> &Skipped;
    /// Facts about the session gathered so far.
    fn meta(&self) -> &SessionMeta;
}

/// Counters of log shapes the adapter did not understand, by kind (`line:<type>`,
/// `block:<type>`, `orphan-result`, `second-result`, `bad-json`, `adapter-error`).
/// A non-zero count is the first sign that a Claude Code update changed the log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skipped {
    counts: Vec<(String, u64)>,
}

impl Skipped {
    /// Count one more shape of this kind.
    pub fn add(&mut self, kind: &str) {
        match self.counts.iter_mut().find(|(k, _)| k == kind) {
            Some((_, n)) => *n += 1,
            None => self.counts.push((kind.to_string(), 1)),
        }
    }

    /// The count for one kind (0 when never seen).
    pub fn get(&self, kind: &str) -> u64 {
        self.counts
            .iter()
            .find(|(k, _)| k == kind)
            .map_or(0, |(_, n)| *n)
    }

    /// The sum of every count.
    pub fn total(&self) -> u64 {
        self.counts.iter().map(|(_, n)| n).sum()
    }

    /// True when nothing was skipped.
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// Every kind and its count, most frequent first (ties in the order first seen).
    pub fn most_common(&self) -> Vec<(String, u64)> {
        let mut sorted = self.counts.clone();
        sorted.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        sorted
    }

    /// "N unknown shapes in this log (block:foo ×3, orphan-result ×1)", or "" when none.
    pub fn summary(&self, most: usize) -> String {
        let total = self.total();
        if total == 0 {
            return String::new();
        }
        let common = self.most_common();
        let kinds: Vec<String> = common
            .iter()
            .take(most)
            .map(|(k, n)| format!("{k} ×{n}"))
            .collect();
        let more = if common.len() > most { ", …" } else { "" };
        let plural = if total == 1 { "" } else { "s" };
        format!(
            "{total} unknown shape{plural} in this log ({}{more})",
            kinds.join(", ")
        )
    }
}
