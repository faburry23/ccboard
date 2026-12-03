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
/// `block:<type>`, `attachment:queued_command`, `orphan-result`, `second-result`,
/// `bad-json`, `adapter-error`).
/// A non-zero count is the first sign that a Claude Code update changed the log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skipped {
    counts: Vec<(String, u64)>,
    /// Up to [`SHAPES_MAX`] example shapes per kind: keys and JSON types, never values
    /// (phase 9.5a).
    shapes: Vec<(String, Vec<String>)>,
}

/// Example shapes kept per kind.
pub const SHAPES_MAX: usize = 3;
/// How deep a shape goes into nested objects.
const SHAPE_DEPTH: usize = 3;

/// Keys whose object is a map keyed by data (answers, model names, file paths, variable
/// names): its keys are never written, only `…` (review ADP-7).
const MAP_HOLDERS: [&str; 6] = [
    "answers",
    "annotations",
    "env",
    "modelUsage",
    "trackedFileBackups",
    "wireToolInputs",
];

/// A value's shape: its keys and their JSON types, nested objects `object{…}` down to a
/// few levels, arrays by their first element; never a value. Keys that do not look like
/// field names (a map keyed by text, a model name with dashes) and the keys of a known
/// map ([`MAP_HOLDERS`]) become `…`.
pub fn shape(v: &serde_json::Value) -> String {
    fn named(k: &str) -> bool {
        let mut chars = k.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && k.len() <= 40
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
    fn go(v: &serde_json::Value, depth: usize, top: bool) -> String {
        go_in(v, depth, top, false)
    }
    fn go_in(v: &serde_json::Value, depth: usize, top: bool, a_map: bool) -> String {
        use serde_json::Value;
        match v {
            Value::Null => "null".into(),
            Value::Bool(_) => "bool".into(),
            Value::Number(_) => "number".into(),
            Value::String(_) => "string".into(),
            Value::Array(a) => match a.first() {
                Some(first) => format!("array[{}]", go(first, depth, false)),
                None => "array[]".into(),
            },
            Value::Object(o) if depth == 0 => {
                let _ = o;
                "object".into()
            }
            Value::Object(o) => {
                let mut seen_other = false;
                let mut fields = Vec::new();
                for (k, v) in o {
                    if named(k) && !a_map {
                        let holder = MAP_HOLDERS.contains(&k.as_str());
                        fields.push(format!("\"{k}\": {}", go_in(v, depth - 1, false, holder)));
                    } else if !seen_other {
                        seen_other = true;
                        fields.push(format!("…: {}", go(v, depth - 1, false)));
                    }
                }
                let body = fields.join(", ");
                if top {
                    format!("{{{body}}}")
                } else {
                    format!("object{{{body}}}")
                }
            }
        }
    }
    go(v, SHAPE_DEPTH, true)
}

impl Skipped {
    /// Count one more shape of this kind.
    pub fn add(&mut self, kind: &str) {
        match self.counts.iter_mut().find(|(k, _)| k == kind) {
            Some((_, n)) => *n += 1,
            None => self.counts.push((kind.to_string(), 1)),
        }
    }

    /// Count one more of this kind and keep the shape of what was not understood, if it
    /// is a new one and fewer than [`SHAPES_MAX`] are kept.
    pub fn note(&mut self, kind: &str, value: &serde_json::Value) {
        self.add(kind);
        let s = shape(value);
        match self.shapes.iter_mut().find(|(k, _)| k == kind) {
            Some((_, list)) => {
                if list.len() < SHAPES_MAX && !list.contains(&s) {
                    list.push(s);
                }
            }
            None => self.shapes.push((kind.to_string(), vec![s])),
        }
    }

    /// The example shapes by kind.
    pub fn shapes(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        self.shapes.iter().cloned().collect()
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
