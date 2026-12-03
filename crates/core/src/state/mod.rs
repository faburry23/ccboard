//! Derived state: structures built from the events, one per slice (PLAN 7.3). Each
//! slice applies events one at a time and says what changed as [`Delta`]s; its
//! snapshot is the whole slice as JSON. The board computes nothing from raw events:
//! everything a pane shows is in a slice.

pub mod background;
pub mod calls;
pub mod context;
pub mod cost;
pub mod diff;
pub mod diffs;
pub mod errors;
pub mod files;
pub mod findings;
pub mod git;
pub mod keyed;
pub mod questions;
pub mod status;
pub mod testruns;
pub mod tests;
pub mod timing;
pub mod todos;
pub mod turns;
pub mod versions;
pub mod web;

use serde::Serialize;
use serde_json::Value;

use crate::adapter::Skipped;
use crate::model::Event;

/// The most entries a list slice keeps (calls, diffs); older ones are dropped, counted in
/// the slice's `dropped`, and only the export still has them (additions.md 9.2).
pub const MAX_ENTRIES: usize = 5_000;

/// One change to a slice, sent to the board as part of a `state` frame.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Delta {
    /// The slice that changed.
    pub slice: &'static str,
    /// What changed.
    #[serde(flatten)]
    pub op: Op,
}

/// What changed in a slice.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// An entry was added or replaced.
    Upsert {
        /// The entry's key (a call id, a path, a turn number).
        key: String,
        /// The whole entry.
        value: Value,
    },
    /// An entry was dropped.
    Remove {
        /// The entry's key.
        key: String,
        /// A capped slice: entries dropped since the session started, this one included.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dropped: Option<u64>,
    },
    /// The whole slice was replaced (small slices).
    Set {
        /// The new slice.
        value: Value,
    },
}

/// An entry added or replaced.
pub fn upsert(slice: &'static str, key: impl ToString, value: &impl Serialize) -> Delta {
    Delta {
        slice,
        op: Op::Upsert {
            key: key.to_string(),
            value: serde_json::to_value(value).unwrap_or(Value::Null),
        },
    }
}

/// Entries dropped from a capped slice, which has now dropped `total` in all.
pub fn removed(slice: &'static str, keys: Vec<String>, total: u64) -> Vec<Delta> {
    let remove = |key| Delta {
        slice,
        op: Op::Remove {
            key,
            dropped: Some(total),
        },
    };
    keys.into_iter().map(remove).collect()
}

/// The whole slice replaced.
pub fn set(slice: &'static str, value: &impl Serialize) -> Delta {
    Delta {
        slice,
        op: Op::Set {
            value: serde_json::to_value(value).unwrap_or(Value::Null),
        },
    }
}

/// One structure built from the events.
pub trait Slice: Serialize {
    /// The slice's name on the wire.
    const NAME: &'static str;

    /// Apply one event; say what changed.
    fn apply(&mut self, event: &Event) -> Vec<Delta>;

    /// The whole slice as JSON.
    fn snapshot(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// Every slice of one session.
#[derive(Default)]
pub struct State {
    /// One line per turn.
    pub turns: turns::Turns,
    /// Tool calls with their results.
    pub calls: calls::Calls,
    /// Files touched.
    pub files: files::Files,
    /// A diff per file change.
    pub diffs: diffs::Diffs,
    /// Test runs.
    pub tests: tests::Tests,
    /// The to-do list.
    pub todos: todos::Todos,
    /// Cost and context size.
    pub cost: cost::Cost,
    /// What Claude has loaded.
    pub context: context::Context,
    /// What Claude asked the user.
    pub questions: questions::Questions,
    /// Background tasks.
    pub background: background::Background,
    /// Everything that needed the user.
    pub errors: errors::Errors,
    /// Web fetches and searches.
    pub web: web::Web,
    /// Git: branch, uncommitted files, commits.
    pub git: git::Git,
    /// Where each turn's time went.
    pub timing: timing::Timing,
    /// Every finding.
    pub findings: findings::Findings,
}

/// The slice names, in the order snapshots are sent.
pub const SLICES: [&str; 15] = [
    "turns",
    "calls",
    "files",
    "diffs",
    "tests",
    "todos",
    "cost",
    "context",
    "questions",
    "background",
    "errors",
    "web",
    "git",
    "timing",
    "findings",
];

/// A call of turn `call_turn` may still get its result when a prompt starts `turn`: a
/// queued prompt starts a turn while calls are in flight. Two turns back, it never will
/// (review STA-12).
pub(crate) fn still_pending(call_turn: u32, turn: u32) -> bool {
    call_turn + 1 >= turn
}

/// What a slice keeps of a call it needs only the name and title of: not its input
/// (Write's whole content).
pub(crate) fn slim(c: &crate::model::ToolCall) -> crate::model::ToolCall {
    crate::model::ToolCall {
        id: c.id.clone(),
        name: c.name.clone(),
        summary: c.summary.clone(),
        ..Default::default()
    }
}

impl State {
    /// The calls each slice keeps while they wait for their result, by slice (tests;
    /// review STA-12).
    pub fn pending_calls(&self) -> [(&'static str, usize); 5] {
        [
            ("turns", self.turns.pending()),
            ("files", self.files.pending()),
            ("diffs", self.diffs.pending()),
            ("errors", self.errors.pending()),
            ("git", self.git.pending()),
        ]
    }

    /// Apply one event to every slice.
    pub fn apply(&mut self, event: &Event) -> Vec<Delta> {
        let mut out = self.turns.apply(event);
        out.extend(self.calls.apply(event));
        out.extend(self.files.apply(event));
        out.extend(self.diffs.apply(event));
        out.extend(self.tests.apply(event));
        out.extend(self.todos.apply(event));
        out.extend(self.cost.apply(event));
        out.extend(self.context.apply(event));
        out.extend(self.questions.apply(event));
        out.extend(self.background.apply(event));
        out.extend(self.errors.apply(event));
        out.extend(self.web.apply(event));
        out.extend(self.git.apply(event));
        out.extend(self.timing.apply(event));
        out.extend(self.findings.apply(event));
        out
    }

    /// Apply events in order.
    pub fn apply_all(&mut self, events: &[Event]) -> Vec<Delta> {
        events.iter().flat_map(|e| self.apply(e)).collect()
    }

    /// The adapter's drift counters changed (the errors slice shows them).
    pub fn set_skipped(&mut self, skipped: &Skipped) -> Vec<Delta> {
        self.errors.set_drift(skipped)
    }

    /// The user's rules file is wrong, or no longer (the errors slice shows it).
    pub fn set_rules_problem(&mut self, problem: Option<&str>) -> Vec<Delta> {
        self.errors.set_rules(problem)
    }

    /// One slice's snapshot.
    pub fn snapshot(&self, slice: &str) -> Option<Value> {
        Some(match slice {
            "turns" => self.turns.snapshot(),
            "calls" => self.calls.snapshot(),
            "files" => self.files.snapshot(),
            "diffs" => self.diffs.snapshot(),
            "tests" => self.tests.snapshot(),
            "todos" => self.todos.snapshot(),
            "cost" => self.cost.snapshot(),
            "context" => self.context.snapshot(),
            "questions" => self.questions.snapshot(),
            "background" => self.background.snapshot(),
            "errors" => self.errors.snapshot(),
            "web" => self.web.snapshot(),
            "git" => self.git.snapshot(),
            "timing" => self.timing.snapshot(),
            "findings" => self.findings.snapshot(),
            _ => return None,
        })
    }
}

/// The first line of a text.
pub fn first_line(text: &str) -> String {
    text.trim().lines().next().unwrap_or("").to_string()
}

/// A prompt squeezed onto one line, with paste wrappers shown as `[paste]`.
pub fn prompt_preview(text: &str) -> String {
    static PASTE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"</?pasted_content[^>]*>").unwrap());
    let replaced = PASTE.replace_all(text, |c: &regex::Captures| {
        if c[0].starts_with("</") {
            String::new()
        } else {
            " [paste] ".to_string()
        }
    });
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}
