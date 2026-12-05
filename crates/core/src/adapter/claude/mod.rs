//! The Claude Code adapter: session-log lines to events, following `docs/LOG_FORMAT.md`.
//!
//! The log format is not a stable API. Unknown line types, block types and keys never
//! stop parsing; the shapes that look like drift are counted in [`Skipped`].

mod assistant;
mod background;
pub(crate) mod bounded;
mod context;
mod result;
pub mod summary;
mod text;
pub mod time;
mod todo;
mod user;

use std::panic::{AssertUnwindSafe, catch_unwind};

use serde_json::Value;

use super::{Adapter, Skipped};
use crate::model::{
    Compaction, ContextKind, CostState, Event, EventBody, Notice, SessionMeta, ToolCall,
};
use bounded::BoundedMap;
use result::PendingCall;
pub use result::{DATA_KEYS, RAW_DATA_KEY};
use text::{opt_str, str_of, truthy, u64_of};
pub use todo::last_in_log as last_todos_in_log;

/// The adapter for one Claude Code session log.
#[derive(Debug, Default)]
pub struct ClaudeAdapter {
    meta: SessionMeta,
    skipped: Skipped,
    custom_title: bool,
    /// Log lines seen, including malformed ones: the next event's `seq`.
    lines: u64,
    /// Calls still waiting for their result.
    calls: BoundedMap<PendingCall>,
    /// Ids that already produced a result.
    answered: BoundedMap<()>,
    /// The task tools' to-do list.
    tasks: todo::Tasks,
}

/// The fields every event takes from its log line.
#[derive(Debug, Clone)]
struct Envelope {
    turn: u32,
    seq: u64,
    ts: Option<String>,
    sidechain: bool,
    uuid: Option<String>,
}

impl Envelope {
    fn event(&self, body: EventBody) -> Event {
        Event {
            turn: self.turn,
            seq: self.seq,
            ts: self.ts.clone(),
            sidechain: self.sidechain,
            uuid: self.uuid.clone(),
            body,
        }
    }
}

impl Adapter for ClaudeAdapter {
    fn feed(&mut self, line: &[u8]) -> Vec<Event> {
        self.lines += 1;
        let Ok(value) = serde_json::from_slice::<Value>(line) else {
            if !line.iter().all(u8::is_ascii_whitespace) {
                self.skipped.add("bad-json");
            }
            return Vec::new();
        };
        if !value.is_object() {
            self.skipped.add("bad-json");
            return Vec::new();
        }
        // A bug in here must cost one line, never the session.
        match catch_unwind(AssertUnwindSafe(|| self.line(&value))) {
            Ok(events) => events,
            Err(_) => {
                self.skipped.note("adapter-error", &value);
                Vec::new()
            }
        }
    }

    fn skipped(&self) -> &Skipped {
        &self.skipped
    }

    fn meta(&self) -> &SessionMeta {
        &self.meta
    }
}

impl ClaudeAdapter {
    /// A new adapter for one session log.
    pub fn new() -> Self {
        Self::default()
    }

    /// An adapter that goes on from the start of a turn in the middle of a log: `turns`
    /// turns and `lines` lines came before, so turn numbers and `seq` match the ones a
    /// reading from line 1 gives (review.md B.7: history from a remembered offset).
    pub fn resume(turns: u32, lines: u64) -> Self {
        let mut a = Self::default();
        a.meta.turns = turns;
        a.lines = lines;
        a
    }

    /// Log lines seen so far, malformed ones included.
    pub fn lines_seen(&self) -> u64 {
        self.lines
    }

    /// An adapter that remembers at most `max` pending and `max` answered call ids
    /// (10,000 by default).
    pub fn with_max_ids(max: usize) -> Self {
        Self {
            calls: BoundedMap::new(max),
            answered: BoundedMap::new(max),
            ..Self::default()
        }
    }

    /// The calls still waiting for their result, oldest first.
    pub fn pending_calls(&self) -> Vec<&ToolCall> {
        self.calls.values().into_iter().map(|p| &p.call).collect()
    }

    /// The ids of calls still waiting for their result, oldest first.
    pub fn pending_ids(&self) -> Vec<&str> {
        self.calls.ids()
    }

    /// The ids of calls that got their result, oldest first (bounded).
    pub fn answered_ids(&self) -> Vec<&str> {
        self.answered.ids()
    }

    fn line(&mut self, d: &Value) -> Vec<Event> {
        #[cfg(test)]
        if PANIC_IN_LINE.with(std::cell::Cell::get) {
            panic!("a bug in the adapter (test)");
        }
        self.update_meta(d);
        let kind = d.get("type").and_then(Value::as_str);
        match kind {
            Some("assistant") => self.assistant(d),
            Some("user") => self.user(d),
            Some("attachment") => self.attachment(d),
            Some("cost-state") => vec![self.cost_state(d)],
            Some("permission-mode") => {
                self.state_line(d, ContextKind::Permission, "permissionMode")
            }
            Some("mode") => self.state_line(d, ContextKind::Mode, "mode"),
            Some("system") => self.system(d),
            _ => {
                if d.get("message").is_some() {
                    self.skipped
                        .note(&format!("line:{}", kind.unwrap_or("None")), d);
                }
                Vec::new()
            }
        }
    }

    fn update_meta(&mut self, d: &Value) {
        let m = &mut self.meta;
        if let Some(id) = opt_str(d, "sessionId") {
            m.session_id = Some(id);
        }
        if m.cwd.is_none() {
            m.cwd = opt_str(d, "cwd").map(|c| crate::paths::slash(&c));
            m.project = m.cwd.as_deref().and_then(project_name);
        }
        if let Some(version) = opt_str(d, "version") {
            m.claude_version = Some(version);
        }
        if m.git_branch.is_none() {
            m.git_branch = opt_str(d, "gitBranch");
        }
        if let Some(title) = opt_str(d, "customTitle") {
            m.title = Some(title);
            self.custom_title = true;
        } else if let Some(title) = opt_str(d, "aiTitle").filter(|_| !self.custom_title) {
            m.title = Some(title);
        }
        if let Some(ts) = opt_str(d, "timestamp") {
            m.started.get_or_insert_with(|| ts.clone());
            m.last = Some(ts);
        }
    }

    fn envelope(&self, d: &Value) -> Envelope {
        Envelope {
            turn: self.meta.turns,
            seq: self.lines,
            ts: opt_str(d, "timestamp"),
            sidechain: truthy(d, "isSidechain"),
            uuid: opt_str(d, "uuid"),
        }
    }

    fn state_line(&self, d: &Value, kind: ContextKind, key: &str) -> Vec<Event> {
        match d.get(key).and_then(Value::as_str) {
            Some(value) => {
                let info = context::from_state_line(kind, value);
                vec![self.envelope(d).event(EventBody::ContextInfo(info))]
            }
            None => Vec::new(),
        }
    }

    fn cost_state(&self, d: &Value) -> Event {
        let models = d.get("modelUsage").and_then(Value::as_object);
        self.envelope(d).event(EventBody::CostState(CostState {
            total_usd: d.get("totalCostUSD").and_then(Value::as_f64).unwrap_or(0.0),
            lines_added: u64_of(d, "totalLinesAdded"),
            lines_removed: u64_of(d, "totalLinesRemoved"),
            model_usage: models.cloned().unwrap_or_default(),
            api_ms: u64_of(d, "totalAPIDuration"),
            wall_ms: u64_of(d, "totalDuration"),
        }))
    }

    fn system(&mut self, d: &Value) -> Vec<Event> {
        let env = self.envelope(d);
        match str_of(d, "subtype") {
            // Slash commands and their output are sometimes logged this way instead.
            "local_command" => match d.get("content").and_then(Value::as_str) {
                Some(content) => self.classify(env, content, 0, false),
                None => Vec::new(),
            },
            "compact_boundary" => {
                let meta = d.get("compactMetadata").cloned().unwrap_or(Value::Null);
                vec![env.event(EventBody::Compaction(Compaction {
                    trigger: opt_str(&meta, "trigger"),
                    pre_tokens: meta.get("preTokens").and_then(Value::as_u64),
                    post_tokens: meta.get("postTokens").and_then(Value::as_u64),
                }))]
            }
            "turn_duration" => match d.get("durationMs").and_then(Value::as_u64) {
                Some(ms) => vec![env.event(EventBody::Notice(Notice {
                    kind: "turn_duration".into(),
                    text: ms.to_string(),
                }))],
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
}

/// The last part of a folder path, the project's name.
fn project_name(cwd: &str) -> Option<String> {
    let trimmed = cwd.trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next()?;
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
thread_local! {
    /// Tests only: make `line` panic, as a bug in the adapter would.
    static PANIC_IN_LINE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adapter_panic_counts_one_adapter_error_and_the_next_line_parses() {
        // ported from ref test_parser.py test_adapter_errors_are_counted_and_strict_still_raises
        // (no strict mode here: the Rust adapter has none)
        let mut a = ClaudeAdapter::default();
        let prompt = br#"{"type": "user", "message": {"content": "hello"}}"#;
        PANIC_IN_LINE.with(|p| p.set(true));
        let events = a.feed(br#"{"type": "assistant", "message": {}}"#);
        PANIC_IN_LINE.with(|p| p.set(false));
        assert!(events.is_empty());
        assert_eq!(a.skipped().get("adapter-error"), 1);
        let events = a.feed(prompt);
        assert!(matches!(
            events[..],
            [Event {
                body: EventBody::UserPrompt(_),
                ..
            }]
        ));
        assert_eq!(a.skipped().get("adapter-error"), 1);
    }
}
