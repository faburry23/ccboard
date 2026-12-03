//! A diff per file change, computed as soon as the call appears (from its input) and
//! replaced by Claude Code's own patch when the result arrives.

use std::collections::HashMap;

use serde::Serialize;

use super::diff::{EDIT_TOOLS, FileDiff, diffs_for, is_file_change, more_files};
use super::keyed::Keyed;
use super::{Delta, MAX_ENTRIES, Slice, removed, upsert};
use crate::model::{Event, EventBody, ToolCall, ToolResult};

/// The diffs of one call.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiffEntry {
    /// The call id.
    pub call_id: String,
    /// The tool.
    pub tool: String,
    /// The turn.
    pub turn: u32,
    /// The call's log line.
    pub seq: u64,
    /// No result yet.
    pub running: bool,
    /// The result was an error: the change did not happen.
    pub failed: bool,
    /// Claude Code says the user changed the file after this edit.
    pub user_modified: bool,
    /// Files changed beyond those listed (Bash).
    pub more_files: u64,
    /// One diff per file, with lines added and removed.
    pub files: Vec<FileDiffEntry>,
}

/// One file's diff with its counts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileDiffEntry {
    /// The diff.
    #[serde(flatten)]
    pub diff: FileDiff,
    /// Lines added.
    pub added: u64,
    /// Lines removed.
    pub removed: u64,
}

fn entries(diffs: Vec<FileDiff>) -> Vec<FileDiffEntry> {
    let entry = |diff: FileDiff| FileDiffEntry {
        added: diff.added(),
        removed: diff.removed(),
        diff,
    };
    diffs.into_iter().map(entry).collect()
}

/// The diffs slice.
#[derive(Debug, Serialize)]
pub struct Diffs {
    diffs: Keyed<DiffEntry>,
    /// Diffs dropped to stay under [`MAX_ENTRIES`] since the session started.
    dropped: u64,
    /// Calls waiting for their result, with their turn.
    #[serde(skip)]
    calls: HashMap<String, (ToolCall, u32)>,
}

impl Default for Diffs {
    fn default() -> Self {
        Self {
            diffs: Keyed::new(MAX_ENTRIES),
            dropped: 0,
            calls: HashMap::new(),
        }
    }
}

impl Diffs {
    /// One call's diffs.
    pub fn get(&self, call_id: &str) -> Option<&DiffEntry> {
        self.diffs.get(call_id)
    }

    /// Every diff, oldest first.
    pub fn all(&self) -> impl Iterator<Item = &DiffEntry> {
        self.diffs.values()
    }

    /// Calls kept while they wait for their result (tests).
    pub fn pending(&self) -> usize {
        self.calls.len()
    }

    fn push(&mut self, entry: DiffEntry) -> Vec<Delta> {
        let id = entry.call_id.clone();
        let gone = self.diffs.push(&id, entry.clone());
        self.dropped = self.diffs.dropped();
        let mut out = removed(Self::NAME, gone, self.dropped);
        out.push(upsert(Self::NAME, &id, &entry));
        out
    }
}

impl Slice for Diffs {
    const NAME: &'static str = "diffs";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) if EDIT_TOOLS.contains(&c.name.as_str()) => {
                self.calls.insert(c.id.clone(), (c.clone(), event.turn));
                self.push(entry(c, event, true, diffs_for(c, None)))
            }
            EventBody::ToolCall(c) if c.name == "Bash" => {
                self.calls.insert(c.id.clone(), (c.clone(), event.turn));
                Vec::new()
            }
            EventBody::ToolResult(r) => self.result(event, r),
            EventBody::UserPrompt(_) => self.stale(event.turn),
            _ => Vec::new(),
        }
    }
}

impl Diffs {
    /// A new prompt: an earlier turn's edit with no result yet stops "running", as the
    /// calls slice marks it stale (review STA-11). A late result still fills it in.
    fn stale(&mut self, turn: u32) -> Vec<Delta> {
        let mut out = Vec::new();
        self.calls
            .retain(|_, (_, t)| super::still_pending(*t, turn));
        for id in self.calls.keys() {
            if let Some(d) = self.diffs.get_mut(id)
                && d.running
                && d.turn < turn
            {
                d.running = false;
                out.push(upsert(Self::NAME, id, &*d));
            }
        }
        out
    }

    fn result(&mut self, event: &Event, r: &ToolResult) -> Vec<Delta> {
        let Some((call, _)) = self.calls.remove(&r.tool_use_id) else {
            return Vec::new();
        };
        if call.name == "Bash" {
            if r.is_error || !is_file_change(&call, Some(r)) {
                return Vec::new();
            }
            let mut e = entry(&call, event, false, diffs_for(&call, Some(r)));
            e.more_files = more_files(Some(r));
            return self.push(e);
        }
        let Some(d) = self.diffs.get_mut(&r.tool_use_id) else {
            return Vec::new();
        };
        d.running = false;
        d.failed = r.is_error;
        d.user_modified = r
            .data
            .get("userModified")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !r.is_error {
            d.files = entries(diffs_for(&call, Some(r)));
        }
        vec![upsert(Self::NAME, &r.tool_use_id, &*d)]
    }
}

fn entry(call: &ToolCall, event: &Event, running: bool, diffs: Vec<FileDiff>) -> DiffEntry {
    DiffEntry {
        call_id: call.id.clone(),
        tool: call.name.clone(),
        turn: event.turn,
        seq: event.seq,
        running,
        failed: false,
        user_modified: false,
        more_files: 0,
        files: entries(diffs),
    }
}
