//! Following one session: the tailer, the adapter, the history kept for jumps into old
//! turns, and Claude's live status. The caller polls; the follower never blocks.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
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
/// The most bytes of events kept, as JSON (9.7a): with long outputs the count alone kept
/// hundreds of MB. Whichever limit is passed first drops the oldest events.
pub const HISTORY_MAX_BYTES: usize = 24 << 20;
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
    /// Time since an origin of its own: when the status is next read (review FOL-7).
    clock: Box<dyn Fn() -> Duration + Send>,
    next_status: Option<Duration>,
    replaying: bool,
    answered: bool,
    history: VecDeque<Event>,
    /// Each kept event's size as JSON, measured once when it is remembered.
    sizes: VecDeque<usize>,
    /// The sum of `sizes`.
    bytes: usize,
    /// Events dropped from the front since the log was first read.
    dropped: u64,
    state: State,
    watchers: Watchers,
    announced: HashSet<String>,
    /// Where each turn's first line starts (review.md B.7), in turn order.
    turn_starts: Vec<TurnStart>,
    /// The turn of each call still waiting for its result, by id.
    call_turns: HashMap<String, u32>,
}

/// Where a turn starts in the log: its first line's byte offset and how many lines came
/// before it (the `seq` an adapter resumed there continues from).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnStart {
    /// The turn.
    pub turn: u32,
    /// The byte offset of its first line.
    pub offset: u64,
    /// The lines before it.
    pub lines: u64,
    /// The turn of the oldest call still waiting for its result when this turn started
    /// (this turn when none was): a reread of this turn starts there (review ADP-13).
    pub waiting_since: u32,
}

/// One turn read again from the log: its events and the bytes read to get them.
#[derive(Debug, Default)]
pub struct Reread {
    /// The turn's events, as a reading from line 1 gives them (without `TodoUpdate`).
    pub events: Vec<Event>,
    /// The bytes read.
    pub read: u64,
}

/// Where to read one turn again in a log: from the start of the turn before it, or of an
/// earlier one with a call still waiting (or its own, for turn 1), to the start of the
/// next one.
#[derive(Debug, Clone)]
pub struct RereadPlan {
    path: PathBuf,
    turn: u32,
    from: TurnStart,
    end: Option<u64>,
}

impl RereadPlan {
    /// Read the turn; empty when the log cannot be read from there.
    pub fn run(&self) -> Reread {
        use std::io::{BufRead, Seek};
        let (turn, from, end) = (self.turn, self.from, self.end);
        let mut out = Reread::default();
        let Ok(mut file) = std::fs::File::open(&self.path) else {
            return out;
        };
        if file.seek(std::io::SeekFrom::Start(from.offset)).is_err() {
            return out;
        }
        let mut reader = std::io::BufReader::new(file);
        // the first line is a prompt: the adapter counts it as `from.turn`
        let mut adapter = ClaudeAdapter::resume(from.turn.saturating_sub(1), from.lines);
        let mut line = Vec::new();
        loop {
            if end.is_some_and(|end| from.offset + out.read >= end) {
                break;
            }
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(n) if n > 0 && line.ends_with(b"\n") => out.read += n as u64,
                _ => break,
            }
            for e in adapter.feed(&line) {
                // a task list rebuilt from part of the log names tasks made earlier only
                // as "Task #N": the to-dos pane has the whole list from its slice
                if e.turn == turn && !matches!(e.body, EventBody::TodoUpdate(_)) {
                    out.events.push(e);
                }
            }
            if adapter.meta().turns > turn {
                break;
            }
        }
        out
    }
}

impl Follower {
    /// A follower for `session`.
    pub fn new(session: Session, dirs: &Dirs, options: Options) -> Self {
        Self::with_tailer(session, dirs, options, |path, offset| {
            Tailer::new(path, offset)
        })
    }

    /// The same follower with `clock` as the time since some origin, for the once a
    /// second status read (tests step it instead of waiting).
    pub fn with_clock(mut self, clock: Box<dyn Fn() -> Duration + Send>) -> Self {
        self.clock = clock;
        self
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
            status: StatusReader::new(dirs, &session.session_id),
            wake: Wake::new(&dirs.app),
            live: None,
            clock: {
                let origin = Instant::now();
                Box::new(move || origin.elapsed())
            },
            next_status: None,
            replaying: true,
            answered: false,
            history: VecDeque::new(),
            sizes: VecDeque::new(),
            bytes: 0,
            dropped: 0,
            state: State::default(),
            watchers: Watchers::with_rules(&dirs.app),
            announced: HashSet::new(),
            turn_starts: Vec::new(),
            call_turns: HashMap::new(),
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
        let mut at = 0;
        let mut events: Vec<Event> = Vec::new();
        for line in bytes[..end].split_inclusive(|b| *b == b'\n') {
            events.extend(self.feed(line, at));
            at += line.len() as u64;
        }
        let cwd = self.adapter.meta().cwd.clone();
        let findings = self.watchers.feed(&events, cwd.as_deref());
        let events = [events, findings].concat();
        self.state.apply_all(&events);
        self.remember(&events);
    }

    /// Read what is new.
    pub fn poll(&mut self) -> Batch {
        self.poll_keeping(true)
    }

    /// Read the log to its end before anyone is greeted (the hub's `Build::run`): the
    /// events and deltas are made and applied one chunk at a time and kept by nothing
    /// but the ring and the state. Polling kept every event of up to 64 MB of lines, and
    /// every delta, in a batch the caller dropped unread: about 340 MB of live heap at the
    /// peak for a 228 MB log, 235 MB above what is kept (docs/MEASURE.md 9.7).
    pub fn catch_up(&mut self) {
        while self.replaying {
            self.poll_keeping(false);
        }
    }

    /// One poll: the tailer's chunks (a few MB each) until the log's end or
    /// [`MAX_READ_PER_POLL`]; each chunk's events are made, watched, remembered and
    /// applied before the next is read, so the live heap holds one chunk's worth above
    /// the ring and the state. With `keep`, the batch carries the events and deltas.
    fn poll_keeping(&mut self, keep: bool) -> Batch {
        let mut batch = Batch::default();
        let title = self.adapter.meta().title.clone();
        let mut events: Vec<Event> = Vec::new();
        let mut deltas = Vec::new();
        let mut any = false;
        loop {
            let chunk = self.tailer.poll();
            if self.tailer.reset {
                self.restart();
                events.clear();
                deltas.clear();
                batch.reset = true;
            }
            let size: u64 = chunk.iter().map(|l| l.len() as u64).sum();
            batch.read += size;
            let mut at = self.tailer.offset.saturating_sub(size);
            let mut new: Vec<Event> = Vec::new();
            for line in &chunk {
                new.extend(self.feed(line, at));
                at += line.len() as u64;
            }
            drop(chunk);
            let cwd = self.adapter.meta().cwd.clone();
            new.extend(self.watchers.feed(&new, cwd.as_deref()));
            if !new.is_empty() {
                any = true;
                self.remember(&new);
                let changed = self.state.apply_all(&new);
                if keep {
                    events.extend(new);
                    deltas.extend(changed);
                }
            }
            if !self.tailer.more || batch.read > MAX_READ_PER_POLL {
                break;
            }
        }
        // a truncation inside the loop started over: the batch says so (replay again)
        batch.replay = self.replaying;
        if !self.tailer.more {
            self.replaying = false;
        }
        batch.status = self.read_status();
        if let Some(finding) = self.awaiting() {
            any = true;
            self.remember(std::slice::from_ref(&finding));
            let changed = self.state.apply_all(std::slice::from_ref(&finding));
            if keep {
                events.push(finding);
                deltas.extend(changed);
            }
        }
        if any {
            deltas.extend(self.state.set_skipped(self.adapter.skipped()));
            if let Some(path) = &self.watchers.risk.rules {
                let rules = crate::watch::rules::current(path);
                deltas.extend(self.state.set_rules_problem(rules.error.as_deref()));
            }
            batch.meta_changed = self.adapter.meta().title != title;
        }
        batch.events = events;
        batch.deltas = if keep { deltas } else { Vec::new() };
        batch
    }

    /// Feed one line that starts at byte `at`, remembering where a new turn starts.
    fn feed(&mut self, line: &[u8], at: u64) -> Vec<Event> {
        let (turns, lines) = (self.adapter.meta().turns, self.adapter.lines_seen());
        let events = self.adapter.feed(line);
        for e in &events {
            match &e.body {
                EventBody::ToolCall(c) => {
                    self.call_turns.insert(c.id.clone(), e.turn);
                }
                EventBody::ToolResult(r) => {
                    self.call_turns.remove(&r.tool_use_id);
                }
                _ => {}
            }
        }
        let turn = self.adapter.meta().turns;
        if turn > turns {
            // only the calls the adapter still waits for (it forgets the oldest past its
            // bound; a call whose result never came is not waited for forever)
            let pending: HashSet<&str> = self.adapter.pending_ids().into_iter().collect();
            self.call_turns
                .retain(|id, _| pending.contains(id.as_str()));
            let waiting_since = self.call_turns.values().copied().min().unwrap_or(turn);
            self.turn_starts.push(TurnStart {
                turn,
                offset: at,
                lines,
                waiting_since: waiting_since.min(turn),
            });
        }
        events
    }

    /// Where `turn` starts in the log; turn 0 (before the first prompt) starts at 0.
    pub fn turn_start(&self, turn: u32) -> Option<TurnStart> {
        if turn == 0 {
            return Some(TurnStart {
                turn: 0,
                offset: 0,
                lines: 0,
                waiting_since: 0,
            });
        }
        let i = self
            .turn_starts
            .binary_search_by_key(&turn, |t| t.turn)
            .ok()?;
        Some(self.turn_starts[i])
    }

    /// Read `turn` again from the log, from where it starts to where the next one does
    /// (history on demand for a turn no longer kept; review.md B.7). Empty when the turn
    /// was never seen.
    pub fn reread_turn(&self, turn: u32) -> Reread {
        self.reread_plan(turn)
            .map(|plan| plan.run())
            .unwrap_or_default()
    }

    /// What [`Follower::reread_turn`] reads, to run without the follower (the hub runs it
    /// off its lock; review PRO-6). None when the turn was never seen.
    pub fn reread_plan(&self, turn: u32) -> Option<RereadPlan> {
        let start = self.turn_start(turn)?;
        // from the turn before, or from the oldest call still waiting when this turn
        // started if that is earlier: such a call can have its result in this turn (a
        // prompt queued while it ran; two queued prompts put it two turns back), and the
        // adapter must know it (review ADP-5, ADP-13)
        let back = if turn >= 2 { turn - 1 } else { turn };
        let from = self
            .turn_start(back.min(start.waiting_since))
            .unwrap_or(start);
        Some(RereadPlan {
            path: self.session.path.clone(),
            turn,
            from,
            end: self.turn_start(turn + 1).map(|t| t.offset),
        })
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
            text: crate::model::AWAITING_APPROVAL.into(),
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

    fn restart(&mut self) {
        self.adapter = ClaudeAdapter::new();
        self.turn_starts.clear();
        self.call_turns.clear();
        self.history.clear();
        self.sizes.clear();
        self.bytes = 0;
        self.dropped = 0;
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
        for event in events {
            let size = json_size(event);
            self.history.push_back(event.clone());
            self.sizes.push_back(size);
            self.bytes += size;
            // the oldest go while either limit is passed (one event, however big, stays);
            // after each push, so a big batch never holds the ring and itself at once
            while self.history.len() > HISTORY_MAX
                || (self.bytes > HISTORY_MAX_BYTES && self.history.len() > 1)
            {
                self.history.pop_front();
                self.bytes -= self.sizes.pop_front().unwrap_or(0);
                self.dropped += 1;
            }
        }
    }

    /// The live status, when it is due (or the wake file was touched) and changed.
    fn read_status(&mut self) -> Option<LiveStatus> {
        let now = (self.clock)();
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

    /// Every event kept (the newest [`HISTORY_MAX`], at most [`HISTORY_MAX_BYTES`]).
    pub fn history(&self) -> impl Iterator<Item = &Event> {
        self.history.iter()
    }

    /// How far into its log this follower has read, in bytes (the debug log's heartbeat:
    /// the log's size minus this is how far behind it is).
    pub fn read_bytes(&self) -> u64 {
        self.tailer.offset
    }

    /// How many events are kept now.
    pub fn kept(&self) -> usize {
        self.history.len()
    }

    /// The bytes the kept events take as JSON.
    pub fn kept_bytes(&self) -> usize {
        self.bytes
    }

    /// Events dropped from the front of the history since the log was first read (an
    /// older turn still comes back through [`Follower::reread_turn`]).
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The kept events of `turn` (at most `limit`), or `None` when that turn is no
    /// longer, or not yet, in the history, or only part of it is (the oldest kept turn
    /// once events were dropped). Nothing after the turn is copied (review PRO-12).
    pub fn events_of_turn(&self, turn: u32, limit: Option<usize>) -> Option<Vec<Event>> {
        let start = self.history.iter().position(|e| e.turn >= turn)?;
        // the oldest kept turn may have lost its start to the bound (review FOL-2)
        if self.history[start].turn != turn || (start == 0 && self.dropped > 0) {
            return None;
        }
        let rest = self
            .history
            .iter()
            .skip(start)
            .take_while(|e| e.turn <= turn);
        let of_turn = rest.filter(|e| e.turn == turn).cloned();
        Some(of_turn.take(limit.unwrap_or(usize::MAX)).collect())
    }
}

/// An event's size as JSON, counted without building the string.
pub fn json_size(event: &Event) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    let _ = serde_json::to_writer(&mut count, event);
    count.0
}

/// When a file last changed, in ms since 1970.
fn modified_ms(path: &std::path::Path) -> Option<i64> {
    let t = std::fs::metadata(path).ok()?.modified().ok()?;
    let d = t.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(d.as_millis()).ok()
}
