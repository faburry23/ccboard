//! Files Claude read, edited, created or changed through commands, with a version per
//! change (port of the reference's `files.py` touch map and `versions.py` counts).

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use serde_json::Value;

use super::diff::{DiffKind, diffs_for, is_file_change};
use super::turns::normalize;
use super::{Delta, Slice, upsert};
use crate::model::{Event, EventBody, ToolCall};

/// Tools that change one file.
const EDIT_TOOLS: [&str; 4] = ["Edit", "MultiEdit", "Write", "NotebookEdit"];

/// One change Claude made to a file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Version {
    /// The turn.
    pub turn: u32,
    /// The log line of the call.
    pub seq: u64,
    /// The call id.
    pub call_id: String,
    /// What made the change.
    pub kind: DiffKind,
    /// Lines added.
    pub added: u64,
    /// Lines removed.
    pub removed: u64,
    /// Claude Code says the user changed the file after this edit.
    pub user_modified: bool,
}

/// One file the session touched.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Touch {
    /// The file (absolute, normalized).
    pub path: String,
    /// Reads.
    pub reads: u32,
    /// Successful Edit, Write, MultiEdit and NotebookEdit calls.
    pub edits: u32,
    /// Bash commands that changed it.
    pub by_command: u32,
    /// Claude created it.
    pub created: bool,
    /// Log line of the latest change's call (or of the read, if never changed).
    pub last_seq: u64,
    /// Turn of the latest change (or read).
    pub last_turn: u32,
    /// Every change, oldest first.
    pub versions: Vec<Version>,
}

impl Touch {
    /// Claude changed it (not only read it).
    pub fn changed(&self) -> bool {
        self.edits > 0 || self.by_command > 0 || self.created
    }
}

/// The files slice.
#[derive(Debug, Default, Serialize)]
pub struct Files {
    files: BTreeMap<String, Touch>,
    /// Calls waiting for their result, with their log line and turn: a version is at
    /// its call (review STA-10).
    #[serde(skip)]
    pending: HashMap<String, (ToolCall, u64, u32)>,
}

impl Files {
    /// One file.
    pub fn get(&self, path: &str) -> Option<&Touch> {
        self.files.get(&normalize(path))
    }

    /// Every file, by path.
    pub fn all(&self) -> impl Iterator<Item = &Touch> {
        self.files.values()
    }

    /// Calls kept while they wait for their result (tests).
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    fn touch(&mut self, path: &str) -> &mut Touch {
        let path = normalize(path);
        self.files.entry(path.clone()).or_insert_with(|| Touch {
            path,
            ..Touch::default()
        })
    }

    fn call(&mut self, event: &Event, c: &ToolCall) -> Vec<Delta> {
        let path = ["file_path", "notebook_path"]
            .iter()
            .find_map(|k| c.input.get(*k).and_then(Value::as_str));
        match (c.name.as_str(), path) {
            ("Read", Some(path)) => {
                let t = self.touch(path);
                t.reads += 1;
                if !t.changed() {
                    (t.last_seq, t.last_turn) = (event.seq, event.turn);
                }
                vec![upsert(Self::NAME, &t.path, &*t)]
            }
            (name, Some(_)) if EDIT_TOOLS.contains(&name) => {
                self.pending
                    .insert(c.id.clone(), (c.clone(), event.seq, event.turn));
                Vec::new()
            }
            ("Bash", _) => {
                self.pending
                    .insert(c.id.clone(), (c.clone(), event.seq, event.turn));
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn result(&mut self, r: &crate::model::ToolResult) -> Vec<Delta> {
        let Some((call, seq, turn)) = self.pending.remove(&r.tool_use_id) else {
            return Vec::new();
        };
        if call.name == "NotebookEdit" && !r.is_error {
            return self.notebook(&call, seq, turn);
        }
        if r.is_error || !is_file_change(&call, Some(r)) {
            return Vec::new();
        }
        let user_modified = r
            .data
            .get("userModified")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut out = Vec::new();
        for d in diffs_for(&call, Some(r)) {
            let version = Version {
                turn,
                seq,
                call_id: call.id.clone(),
                kind: d.kind,
                added: d.added(),
                removed: d.removed(),
                user_modified,
            };
            let t = self.touch(&d.path);
            if call.name == "Bash" {
                t.by_command += 1;
            } else {
                t.edits += 1;
                t.created |= d.kind == DiffKind::Create;
            }
            (t.last_seq, t.last_turn) = (seq, turn);
            if t.versions.last().is_none_or(|v| v.call_id != call.id) {
                t.versions.push(version);
            }
            out.push(upsert(Self::NAME, &t.path, &*t));
        }
        out
    }
}

impl Files {
    /// A NotebookEdit changed its notebook: an edit with a version and no line counts
    /// (its result has no patch; review STA-9).
    fn notebook(&mut self, call: &ToolCall, seq: u64, turn: u32) -> Vec<Delta> {
        let Some(path) = call.input.get("notebook_path").and_then(Value::as_str) else {
            return Vec::new();
        };
        let version = Version {
            turn,
            seq,
            call_id: call.id.clone(),
            kind: DiffKind::Edit,
            added: 0,
            removed: 0,
            user_modified: false,
        };
        let t = self.touch(path);
        t.edits += 1;
        (t.last_seq, t.last_turn) = (seq, turn);
        t.versions.push(version);
        vec![upsert(Self::NAME, &t.path, &*t)]
    }
}

impl Slice for Files {
    const NAME: &'static str = "files";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) => self.call(event, c),
            EventBody::UserPrompt(_) => {
                self.pending
                    .retain(|_, (_, _, t)| super::still_pending(*t, event.turn));
                Vec::new()
            }
            EventBody::ToolResult(r) => self.result(r),
            _ => Vec::new(),
        }
    }
}
