//! A whole session grouped into turns, each tool call paired with its result; shared
//! by every export format (port of the reference's `export/transcript.py`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::adapter::Adapter;
use crate::adapter::claude::ClaudeAdapter;
use crate::model::{Event, EventBody, SessionMeta, TodoItem, ToolCall, ToolResult, UserPrompt};
use crate::store::notes::Mark;

/// A tool call and its result.
#[derive(Debug, Clone)]
pub struct Step {
    /// The call.
    pub call: ToolCall,
    /// From a subagent.
    pub sidechain: bool,
    /// The result, once it arrived.
    pub result: Option<ToolResult>,
}

/// One thing in a turn, in log order.
#[derive(Debug, Clone)]
pub enum Item {
    /// Text, thinking, a notice or a compaction (the event as is).
    Event(Box<Event>),
    /// A tool call and its result (an index into the transcript's steps).
    Step(usize),
}

/// One prompt and what followed it.
#[derive(Debug, Clone)]
pub struct Turn {
    /// The turn number (0 = anything before the first prompt).
    pub number: u32,
    /// The prompt, with its envelope.
    pub prompt: Option<(Event, UserPrompt)>,
    /// What followed, in order.
    pub items: Vec<Item>,
}

/// A session ready to export.
#[derive(Debug, Clone)]
pub struct Transcript {
    /// The log it came from.
    pub path: PathBuf,
    /// The session's facts.
    pub meta: SessionMeta,
    /// The turns.
    pub turns: Vec<Turn>,
    /// Every tool call with its result.
    pub steps: Vec<Step>,
    /// The final to-do list.
    pub todos: Vec<TodoItem>,
    /// Every event, in order.
    pub events: Vec<Event>,
    /// The user's notes for the session.
    pub notes: String,
    /// The session's bookmarks.
    pub marks: Vec<Mark>,
    /// Each changed file's content before its first change, by `tool_use_id`, when the
    /// caller has it (a redacted export gives it redacted); `None`: the review reads it
    /// from the log.
    pub originals: Option<HashMap<String, Option<String>>>,
}

impl Transcript {
    /// Read and group a log.
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let mut adapter = ClaudeAdapter::new();
        let events: Vec<Event> = bytes
            .split_inclusive(|b| *b == b'\n')
            .flat_map(|l| adapter.feed(l))
            .collect();
        Ok(Self::build(path, adapter.meta().clone(), events))
    }

    /// Only one turn of it (phase 9.3d): that turn's events, regrouped, and its notes and
    /// bookmarks; the session's facts stay.
    pub fn only_turn(&self, turn: u32) -> Self {
        let events = self
            .events
            .iter()
            .filter(|e| e.turn == turn)
            .cloned()
            .collect();
        let mut one = Self::build(&self.path, self.meta.clone(), events);
        one.notes = self.notes.clone();
        one.originals = self.originals.clone();
        one.marks = self
            .marks
            .iter()
            .filter(|m| m.turn == i64::from(turn))
            .cloned()
            .collect();
        one
    }

    /// Group events into turns.
    pub fn build(path: &Path, meta: SessionMeta, events: Vec<Event>) -> Self {
        let mut turns = vec![Turn {
            number: 0,
            prompt: None,
            items: Vec::new(),
        }];
        let mut steps: Vec<Step> = Vec::new();
        let mut index = std::collections::HashMap::new();
        let mut todos = Vec::new();
        for e in &events {
            let current = turns.last_mut().expect("there is always a turn");
            match &e.body {
                EventBody::UserPrompt(p) => turns.push(Turn {
                    number: e.turn,
                    prompt: Some((e.clone(), p.clone())),
                    items: Vec::new(),
                }),
                EventBody::ToolCall(c) => {
                    index.insert(c.id.clone(), steps.len());
                    current.items.push(Item::Step(steps.len()));
                    steps.push(Step {
                        call: c.clone(),
                        sidechain: e.sidechain,
                        result: None,
                    });
                }
                EventBody::ToolResult(r) => {
                    if let Some(i) = index.get(&r.tool_use_id) {
                        steps[*i].result = Some(r.clone());
                    }
                }
                EventBody::TodoUpdate(u) => todos = u.items.clone(),
                EventBody::AssistantText(_)
                | EventBody::Thinking(_)
                | EventBody::Notice(_)
                | EventBody::Compaction(_) => current.items.push(Item::Event(Box::new(e.clone()))),
                _ => {}
            }
        }
        if turns[0].items.is_empty() {
            turns.remove(0);
        }
        Self {
            path: path.to_path_buf(),
            meta,
            turns,
            steps,
            todos,
            events,
            notes: String::new(),
            marks: Vec::new(),
            originals: None,
        }
    }
}
