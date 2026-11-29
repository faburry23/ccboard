//! Following one session: the tailer, the adapter, the history kept for jumps into old
//! turns, and Claude's live status. The caller polls; the follower never blocks.

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::locator::Session;
use super::status::{LiveStatus, LogFacts, StatusReader};
use super::tailer::{Tailer, end_offset};
use super::wake::Wake;
use crate::adapter::Adapter;
use crate::adapter::claude::ClaudeAdapter;
use crate::model::{Event, EventBody};
use crate::paths::Dirs;
use crate::state::{Delta, State};
use crate::watch::Watchers;

/// Events kept for jumps into old turns; older ones are dropped.
pub const HISTORY_MAX: usize = 20_000;
/// The most bytes one poll reads.
pub const MAX_READ_PER_POLL: u64 = 64 * 1024 * 1024;
/// The shortest time between two reads of Claude's live status (unless woken).
pub const STATUS_EVERY: Duration = Duration::from_secs(1);

/// What one poll found.
#[derive(Debug, Default)]
pub struct Batch {
    /// New events (may be empty).
    pub events: Vec<Event>,
    /// Still catching up on what the log held before.
    pub replay: bool,
    /// The log was truncated or replaced: everything starts over.
    pub reset: bool,
    /// The live status, when it was read and differs from the last read.
    pub status: Option<LiveStatus>,
    /// The session's title changed.
    pub meta_changed: bool,
    /// Bytes read from the log.
    pub read: u64,
    /// What changed in the derived state.
    pub deltas: Vec<Delta>,
}

/// How to start following.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Start at the end of the log: parse the history but do not return it.
    pub tail: bool,
}

/// Follows one session log.
pub struct Follower {
    session: Session,
    adapter: ClaudeAdapter,
    tailer: Tailer,
    status: StatusReader,
    wake: Wake,
    live: Option<LiveStatus>,
    next_status: Option<Instant>,
    replaying: bool,
    answered: bool,
    history: VecDeque<Event>,
    state: State,
    watchers: Watchers,
    announced: HashSet<String>,
}

impl Follower {
    /// A follower for `session`.
    pub fn new(session: Session, dirs: &Dirs, options: Options) -> Self {
        Self::with_tailer(session, dirs, options, |path, offset| {
            Tailer::new(path, offset)
        })
    }

    /// A follower whose tailer is made by `make` (tests use small chunks).
    pub fn with_tailer(
        session: Session,
        dirs: &Dirs,
        options: Options,
        make: impl Fn(&std::path::Path, u64) -> Tailer,
    ) -> Self {
        let mut follower = Self {
            adapter: ClaudeAdapter::new(),
            tailer: make(&session.path, 0),
            status: StatusReader::new(&dirs.claude, &session.session_id),
            wake: Wake::new(&dirs.app),
            live: None,
            next_status: None,
            replaying: true,
            answered: false,
            history: VecDeque::new(),
            state: State::default(),
            watchers: Watchers::with_rules(&dirs.app),
            announced: HashSet::new(),
            session,
        };
        if options.tail {
            let offset = end_offset(&follower.session.path);
            follower.parse_history(offset);
            follower.tailer = make(&follower.session.path, offset);
        }
        follower
    }

    /// Parse (but do not return) the log up to `offset`, so turn numbers and call
    /// pairing stay right when starting at the end.
    fn parse_history(&mut self, offset: u64) {
        let Ok(bytes) = std::fs::read(&self.session.path) else {
            return;
        };
        let end = (offset as usize).min(bytes.len());
        let events: Vec<Event> = bytes[..end]
            .split_inclusive(|b| *b == b'\n')
            .flat_map(|line| self.adapter.feed(line))
            .collect();
        let cwd = self.adapter.meta().cwd.clone();
        let findings = self.watchers.feed(&events, cwd.as_deref());
        let events = [events, findings].concat();
        self.state.apply_all(&events);
        self.remember(&events);
    }

    /// Read what is new.
    pub fn poll(&mut self) -> Batch {
        let mut batch = Batch::default();
        let lines = self.read_lines(&mut batch);
        batch.replay = self.replaying;
        let title = self.adapter.meta().title.clone();
        let mut events: Vec<Event> = lines
            .iter()
            .flat_map(|line| self.adapter.feed(line))
            .collect();
        let cwd = self.adapter.meta().cwd.clone();
        events.extend(self.watchers.feed(&events, cwd.as_deref()));
        if !self.tailer.more {
            self.replaying = false;
        }
        self.remember(&events);
        batch.status = self.read_status();
        if let Some(finding) = self.awaiting() {
            self.remember(std::slice::from_ref(&finding));
            events.push(finding);
        }
        if !events.is_empty() {
            batch.deltas = self.state.apply_all(&events);
            batch
                .deltas
                .extend(self.state.set_skipped(self.adapter.skipped()));
            if let Some(path) = &self.watchers.risk.rules {
                let rules = crate::watch::rules::current(path);
                batch
                    .deltas
                    .extend(self.state.set_rules_problem(rules.error.as_deref()));
            }
            batch.meta_changed = self.adapter.meta().title != title;
        }
        batch.events = events;
        batch
    }

    /// The permission prompt is open: if the newest pending Bash call is risky, say so
    /// once ("awaiting your approval").
    fn awaiting(&mut self) -> Option<Event> {
        if self.live.as_ref().map(|l| l.state) != Some(super::status::LiveState::NeedsApproval) {
            return None;
        }
        let pending = self.adapter.pending_calls();
        let call = pending.iter().rev().find(|c| c.name == "Bash")?;
        let risky = self.watchers.risk.risky.get(&call.id)?;
        if !self.announced.insert(call.id.clone()) {
            return None;
        }
        let finding = crate::model::Finding {
            text: "awaiting your approval".into(),
            detail: risky.text.clone(),
            ..risky.clone()
        };
        let last = self.history.back();
        Some(Event {
            turn: self.adapter.meta().turns,
            seq: last.map_or(0, |e| e.seq),
            ts: last.and_then(|e| e.ts.clone()),
            sidechain: false,
            uuid: None,
            body: EventBody::Finding(finding),
        })
    }

    fn read_lines(&mut self, batch: &mut Batch) -> Vec<Vec<u8>> {
        let mut lines = Vec::new();
        loop {
            let chunk = self.tailer.poll();
            if self.tailer.reset {
                self.restart();
                lines.clear();
                batch.reset = true;
            }
            batch.read += chunk.iter().map(|l| l.len() as u64).sum::<u64>();
            lines.extend(chunk);
            if !self.tailer.more || batch.read > MAX_READ_PER_POLL {
                return lines;
            }
        }
    }

    fn restart(&mut self) {
        self.adapter = ClaudeAdapter::new();
        self.history.clear();
        self.state = State::default();
        let rules = self.watchers.risk.rules.take();
        self.watchers = Watchers::default();
        self.watchers.risk.rules = rules;
        self.announced.clear();
        self.answered = false;
        self.replaying = true;
    }

    fn remember(&mut self, events: &[Event]) {
        for event in events {
            match &event.body {
                EventBody::AssistantText(t) => self.answered = t.r#final && !t.is_error,
                EventBody::UserPrompt(_)
                | EventBody::ToolCall(_)
                | EventBody::ToolResult(_)
                | EventBody::Thinking(_) => self.answered = false,
                _ => {}
            }
        }
        self.history.extend(events.iter().cloned());
        let extra = self.history.len().saturating_sub(HISTORY_MAX);
        self.history.drain(..extra);
    }

    /// The live status, when it is due (or the wake file was touched) and changed.
    fn read_status(&mut self) -> Option<LiveStatus> {
        let now = Instant::now();
        let woken = self.wake.fired();
        if !woken && self.next_status.is_some_and(|due| now < due) {
            return None;
        }
        self.next_status = Some(now + STATUS_EVERY);
        let mut status = self.status.read(self.facts());
        if status.inferred {
            // no live file, so no statusUpdatedAt: the state began when the log last
            // changed into it (a state the log keeps keeps its start)
            status.since = match &self.live {
                Some(prev) if prev.inferred && prev.state == status.state => prev.since,
                _ => modified_ms(&self.session.path),
            };
        }
        if self.live.as_ref() == Some(&status) {
            return None;
        }
        self.live = Some(status.clone());
        Some(status)
    }

    fn facts(&self) -> LogFacts {
        let pending = self.adapter.pending_calls();
        LogFacts {
            open_question: pending.iter().any(|c| c.name == "AskUserQuestion"),
            open_call: !pending.is_empty(),
            answered: self.answered,
        }
    }

    /// What Claude is running right now: the newest call without a result ("" when none).
    pub fn doing(&self) -> String {
        let pending = self.adapter.pending_calls();
        pending
            .last()
            .map(|c| c.summary.clone())
            .unwrap_or_default()
    }

    /// The id of the call Claude waits on: the newest question when one is open, else the
    /// newest call without a result.
    pub fn waiting_on(&self) -> Option<String> {
        let pending = self.adapter.pending_calls();
        let ask = pending.iter().rev().find(|c| c.name == "AskUserQuestion");
        ask.or(pending.last()).map(|c| c.id.clone())
    }

    /// The session followed.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The adapter, for its session facts and drift counters.
    pub fn adapter(&self) -> &ClaudeAdapter {
        &self.adapter
    }

    /// Pause or resume a replay of an archived log (no effect on a live one).
    pub fn set_paused(&mut self, paused: bool) {
        self.tailer.set_paused(paused);
    }

    /// For a replay: (paused, done). None when following a live log.
    pub fn replay_state(&self) -> Option<(bool, bool)> {
        self.tailer.replay_state()
    }

    /// The derived state.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// The derived state, to refresh what is read outside the log (git).
    pub fn state_mut(&mut self) -> &mut State {
        &mut self.state
    }

    /// The last live status read.
    pub fn live(&self) -> Option<&LiveStatus> {
        self.live.as_ref()
    }

    /// True while catching up on what the log held before.
    pub fn replaying(&self) -> bool {
        self.replaying
    }

    /// Every event kept (the newest [`HISTORY_MAX`]).
    pub fn history(&self) -> impl Iterator<Item = &Event> {
        self.history.iter()
    }

    /// The kept events from the start of `turn` on (at most `limit`), or `None` when
    /// that turn is no longer, or not yet, in the history.
    pub fn events_of_turn(&self, turn: u32, limit: Option<usize>) -> Option<Vec<Event>> {
        let start = self.history.iter().position(|e| e.turn >= turn)?;
        if self.history[start].turn != turn {
            return None;
        }
        let rest = self.history.iter().skip(start).cloned();
        Some(rest.take(limit.unwrap_or(usize::MAX)).collect())
    }
}

/// When a file last changed, in ms since 1970.
fn modified_ms(path: &std::path::Path) -> Option<i64> {
    let t = std::fs::metadata(path).ok()?.modified().ok()?;
    let d = t.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(d.as_millis()).ok()
}
