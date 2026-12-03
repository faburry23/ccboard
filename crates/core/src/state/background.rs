//! Background tasks and monitors: what started, what is still running, how each ended.

use serde::Serialize;

use super::{Delta, Slice, upsert};
use crate::model::{BackgroundKind, Event, EventBody};

/// One background task.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Task {
    /// The task id.
    pub task_id: String,
    /// The call that started it: a notification may name the task by it (a background
    /// agent's, review LEAD-1). Not sent; for a background agent it is the task id.
    #[serde(skip)]
    pub tool_use_id: String,
    /// Bash command or monitor.
    pub kind: BackgroundKind,
    /// Its description or first command line.
    pub label: String,
    /// The full command.
    pub command: String,
    /// Where it writes its output.
    pub output_path: Option<String>,
    /// Moved to the background after a timeout.
    pub moved: bool,
    /// When it started.
    pub started: Option<String>,
    /// The turn it started in.
    pub turn: u32,
    /// The log line that started it.
    pub seq: u64,
    /// The log line that ended it (the notification with its status).
    pub end_seq: Option<u64>,
    /// The turn it ended in.
    pub end_turn: Option<u32>,
    /// `running`, `completed`, `failed`, `stopped` or `killed`.
    pub status: String,
    /// When it ended.
    pub ended: Option<String>,
    /// The last summary Claude Code wrote.
    pub summary: String,
    /// The exit code, when known.
    pub exit_code: Option<i32>,
    /// Monitor events seen.
    pub events: u32,
    /// The newest monitor event.
    pub last_event: String,
}

/// The background slice.
#[derive(Debug, Default, Serialize)]
pub struct Background {
    tasks: Vec<Task>,
}

impl Background {
    /// Every task, oldest first.
    pub fn all(&self) -> &[Task] {
        &self.tasks
    }

    /// Tasks still running.
    pub fn running(&self) -> usize {
        self.tasks.iter().filter(|t| t.status == "running").count()
    }
}

impl Slice for Background {
    const NAME: &'static str = "background";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::BackgroundStart(s) => {
                let task = Task {
                    task_id: s.task_id.clone(),
                    tool_use_id: s.tool_use_id.clone(),
                    kind: s.kind,
                    label: s.label.clone(),
                    command: s.command.clone(),
                    output_path: s
                        .output_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned()),
                    moved: s.moved,
                    started: s.started.clone(),
                    turn: event.turn,
                    seq: event.seq,
                    end_seq: None,
                    end_turn: None,
                    status: "running".into(),
                    ended: None,
                    summary: String::new(),
                    exit_code: None,
                    events: 0,
                    last_event: String::new(),
                };
                // a restarted task keeps its place, as the board keeps a known key's
                // (review STA-13)
                match self.tasks.iter_mut().find(|t| t.task_id == task.task_id) {
                    Some(old) => *old = task.clone(),
                    None => self.tasks.push(task.clone()),
                }
                vec![upsert(Self::NAME, &task.task_id, &task)]
            }
            EventBody::BackgroundEvent(b) => {
                // by its task id, or by the call that started it (review LEAD-1)
                let by_call = |t: &Task| {
                    b.tool_use_id
                        .as_deref()
                        .is_some_and(|id| !id.is_empty() && t.tool_use_id == id)
                };
                let found = self.tasks.iter().position(|t| t.task_id == b.task_id);
                let Some(t) = found
                    .or_else(|| self.tasks.iter().position(by_call))
                    .map(|i| &mut self.tasks[i])
                else {
                    return Vec::new();
                };
                if let Some(status) = &b.status {
                    t.status = status.clone();
                    t.ended = event.ts.clone();
                    t.end_seq = Some(event.seq);
                    t.end_turn = Some(event.turn);
                }
                if !b.text.is_empty() {
                    t.summary = b.text.clone();
                }
                if !b.event.is_empty() {
                    t.events += 1;
                    t.last_event = b.event.clone();
                }
                t.exit_code = b.exit_code.or(t.exit_code);
                if let (Some(p), None) = (&b.output_path, &t.output_path) {
                    t.output_path = Some(p.to_string_lossy().into_owned());
                }
                vec![upsert(Self::NAME, &t.task_id, &*t)]
            }
            _ => Vec::new(),
        }
    }
}
