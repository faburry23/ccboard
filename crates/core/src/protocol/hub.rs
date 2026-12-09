//! The hub: one follower per followed session, shared by the subscriptions that want
//! it, and a bounded outbound queue per client (PLAN 7.2, 8; port of the reference's
//! `monitor/hub.py`, without a network: the server feeds it text and drains the queues).
//!
//! Deciding what to send happens under the hub's lock; sending is the server's job, one
//! queue per client, so a slow client never stalls the others. A client 1,000 frames
//! behind is dropped (its queue closes) and reconnects on its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::frames::{
    ClientFrame, HistorySpec, ServerFrame, ServerInfo, SessionInfo, VERSION, WireDelta,
    parse_client,
};
use super::notify::{Notice, Notifier};
use crate::adapter::Adapter;
use crate::follow::follower::json_size;
use crate::follow::locator::recent_projects;
use crate::follow::tailer::Tailer;
use crate::follow::watch::watch_into;
use crate::follow::{Follower, Locator, Options, RereadPlan, Target};
use crate::model::{Event, EventBody};
use crate::paths::{Dirs, now_secs};
use crate::shell::Shell;
use crate::state::git::GitRead;
use crate::state::{Delta, SLICES};
use crate::store::archive::Recorder;
use crate::store::db::Connection;
use crate::store::search::iso;

/// Frames waiting for one client before it counts as dead.
pub const QUEUE_MAX: usize = 1000;
/// A snapshot or events frame stays under this many bytes of events.
pub const CHUNK_BYTES: usize = 1 << 20;
/// The events a new subscription gets (9.7b): the newest this many, not the whole ring;
/// older turns come back through `history`.
pub const FIRST_PAGE: usize = 2_000;
/// A follower nobody subscribes to is closed after this long.
pub const IDLE_CLOSE: Duration = Duration::from_secs(30);
/// The status is sent on change and at least this often.
pub const STATUS_EVERY: Duration = Duration::from_secs(5);
/// A client silent for this long is dropped.
pub const SILENCE_MAX: Duration = Duration::from_secs(60);
/// The settings that change what the app does by itself, for the debug log's header
/// (owner's note 20): the two follow choices, whether a lock or a last session is saved,
/// quiet hours, recording. Yes/no and choices only.
fn log_settings(db: Option<&rusqlite::Connection>) {
    let Some(values) = db.and_then(|c| crate::store::settings::get_all(c).ok()) else {
        return;
    };
    let text = |k: &str| {
        values
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let set = |k: &str| values.get(k).is_some_and(|v| !v.is_null() && v != "");
    let recording = values
        .get("recording")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    tracing::info!(
        on_new_session = text(crate::follow::ON_NEW_SESSION),
        on_session_end = text(crate::follow::ON_SESSION_END),
        lock_saved = set("follow.lock"),
        last_saved = set("follow.last"),
        quiet_hours = set(super::notify::QUIET_FROM),
        recording,
        "settings at start"
    );
}

/// How often the debug log's heartbeat is written.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(60);

/// What a heartbeat says (owner's note 20): ids, counts and sizes only.
#[derive(Debug, Clone, PartialEq)]
pub struct Beat {
    /// Clients connected (windows, browser tabs).
    pub clients: usize,
    /// Sessions followed.
    pub followers: usize,
    /// This process's memory, in MB.
    pub rss_mb: u64,
    /// Each followed session.
    pub sessions: Vec<BeatSession>,
}

/// One followed session in a heartbeat.
#[derive(Debug, Clone, PartialEq)]
pub struct BeatSession {
    /// Its id.
    pub id: String,
    /// Its log's size, in MB.
    pub log_mb: f64,
    /// How much of its log is not read yet, in KB.
    pub behind_kb: u64,
    /// The events held for it.
    pub events: usize,
}

/// This process's resident memory, in MB (0 when it cannot be read).
fn own_rss_mb() -> u64 {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let pid = Pid::from_u32(std::process::id());
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    system.process(pid).map_or(0, |p| p.memory() / 1_000_000)
}

/// The debug line for a board's `log` frame: `what` and its facts, kept short and plain
/// so nothing of a session can ride along: strings, numbers, bools and lists of them, a
/// string cut at [`BOARD_TEXT_MAX`] characters, at most [`BOARD_KEYS_MAX`] facts and 8
/// items a list; an object is dropped.
pub fn board_line(what: &str, data: &serde_json::Map<String, Value>) -> String {
    fn short(text: &str) -> String {
        text.chars().take(BOARD_TEXT_MAX).collect()
    }
    fn plain(v: &Value) -> Option<String> {
        match v {
            Value::String(s) => Some(format!("{:?}", short(s))),
            Value::Number(_) | Value::Bool(_) | Value::Null => Some(v.to_string()),
            _ => None,
        }
    }
    let facts: Vec<String> = data
        .iter()
        .take(BOARD_KEYS_MAX)
        .filter_map(|(k, v)| {
            let shown = match v {
                Value::Array(items) => {
                    let kept: Vec<String> = items.iter().take(8).filter_map(plain).collect();
                    Some(format!("[{}]", kept.join(",")))
                }
                v => plain(v),
            }?;
            Some(format!("{}={shown}", short(k)))
        })
        .collect();
    format!("board: {} {}", short(what), facts.join(" "))
        .trim_end()
        .to_string()
}

/// A board log line's longest string.
pub const BOARD_TEXT_MAX: usize = 64;
/// A board log line's most facts.
pub const BOARD_KEYS_MAX: usize = 16;

/// How often the locator looks for a newer session.
pub const LOCATE_EVERY: Duration = Duration::from_secs(1);

/// What the hub needs to know.
pub struct HubConfig {
    /// Claude Code's folder and this app's folder.
    pub dirs: Dirs,
    /// The folder a `project: null` subscription means.
    pub project: PathBuf,
    /// Archive and index the followed sessions.
    pub record: bool,
    /// Recording stays off whatever the settings say (`ccboard serve --no-record`).
    pub forced_off: bool,
    /// Native actions.
    pub shell: Arc<dyn Shell>,
}

/// One connected client.
struct Client {
    tx: SyncSender<String>,
    subs: BTreeMap<String, String>,
    system: bool,
    last_seen: Instant,
}

/// One followed target (a project, a session, or "any") and its follower.
struct Entry {
    locator: Locator,
    follower: Option<Follower>,
    recorder: Option<Recorder>,
    _watcher: Option<notify::RecommendedWatcher>,
    last_status: Option<ServerFrame>,
    status_sent: Option<Instant>,
    next_locate: Option<Instant>,
    empty_since: Option<Instant>,
    skipped_sent: u64,
    owner: bool,
    project: Option<String>,
    /// The git slice needs reading (a new session, or a tool result since).
    git_due: bool,
    /// A replay of an archived log at this speed (PLAN 3.6); never recorded again.
    pace: Option<f64>,
    /// The replay state last sent: (paused, done).
    replay_sent: Option<(bool, bool)>,
    git_at: Option<Instant>,
    /// A follower is being built for it on a worker (review PRO-6).
    building: bool,
    /// The recorder, out on a worker taking the archive's lock over, for this log.
    recorder_job: Option<(PathBuf, Receiver<Recorder>)>,
    /// Git being read on a worker for this log, off the hub's lock (review PRO-6 = STA-2).
    git_job: Option<(PathBuf, Receiver<GitRead>)>,
    /// The call a permission prompt asked about, until its result (phase 9.3b).
    asked: Option<String>,
}

/// Git is read at most this often, and only after something happened (a tool result).
pub const GIT_EVERY: Duration = Duration::from_secs(2);
/// The archive is swept with the retention settings this often (PLAN 12; review B.4)...
pub const CLEAN_EVERY: Duration = Duration::from_secs(3600);
/// ...the first time this long after the hub's first tick, so starting stays fast.
pub const CLEAN_FIRST: Duration = Duration::from_secs(120);
/// PLAN 12's defaults for `archive_days` and `archive_max_mb`.
pub const ARCHIVE_DAYS: f64 = 90.0;
/// See [`ARCHIVE_DAYS`].
pub const ARCHIVE_MAX_MB: f64 = 2000.0;

/// The hub. Share it with `Arc`; every method takes `&self`.
pub struct Hub {
    inner: Mutex<Inner>,
    wake_tx: Sender<()>,
    wake_rx: Mutex<Receiver<()>>,
}

pub(super) struct Inner {
    pub(super) cfg: HubConfig,
    clients: BTreeMap<u64, Client>,
    next_id: u64,
    entries: BTreeMap<String, Entry>,
    pub(super) db: Option<Connection>,
    /// The folder `ccboard pane dev` serves a pane from (step 8.2).
    pub(super) dev_pane: Option<std::path::PathBuf>,
    started: String,
    system: Option<sysinfo::System>,
    /// When the system is sampled next: once a second, however often the hub ticks
    /// (PLAN 2.2; review PRO-5).
    next_system: Option<Instant>,
    wake_tx: Sender<()>,
    /// When the archive is swept next (set on the first tick).
    next_clean: Option<Instant>,
    /// Each session's notifier, by session id: one however many entries follow it, so an
    /// event is posted once (review PRO-10).
    notifiers: BTreeMap<String, Notifier>,
    /// The Claude Code sessions running, as last sent (3.2).
    live: Vec<crate::follow::LiveSession>,
    /// When they are looked at next.
    next_live: Option<Instant>,
    /// When the debug log's heartbeat is written next (owner's note 20).
    next_heartbeat: Option<Instant>,
    /// Followers built on workers for a tick's switch, to install (review PRO-6).
    built_tx: Sender<Built>,
    built_rx: Receiver<Built>,
    /// History answers read again from a log on workers, to send (review PRO-6).
    history_tx: Sender<Answer>,
    history_rx: Receiver<Answer>,
}

/// A turn read again on a worker: the client, its subscription, the turn, the events.
type Answer = (u64, String, u32, Vec<Event>);

impl Hub {
    /// A hub with no clients yet.
    pub fn new(cfg: HubConfig) -> Arc<Self> {
        let (wake_tx, wake_rx) = channel();
        let (built_tx, built_rx) = channel();
        let (history_tx, history_rx) = channel();
        // always open: settings, layouts, notes and bookmarks live there whether or not
        // sessions are recorded; `record` gates the archive and the index only (review B.2)
        let db = crate::store::db::open(&crate::store::db_path(&cfg.dirs.app))
            .map_err(|e| tracing::warn!(error = %e, "cannot open the database"))
            .ok();
        log_settings(db.as_ref());
        let inner = Inner {
            cfg,
            clients: BTreeMap::new(),
            next_id: 1,
            entries: BTreeMap::new(),
            db,
            dev_pane: None,
            started: iso(now_secs()),
            system: None,
            next_system: None,
            wake_tx: wake_tx.clone(),
            next_clean: None,
            notifiers: BTreeMap::new(),
            live: Vec::new(),
            next_live: None,
            next_heartbeat: None,
            built_tx,
            built_rx,
            history_tx,
            history_rx,
        };
        Arc::new(Self {
            inner: Mutex::new(inner),
            wake_tx,
            wake_rx: Mutex::new(wake_rx),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A new client: its id and the queue of frames (JSON text) to send it. `welcome`
    /// is already queued.
    pub fn connect(&self) -> (u64, Receiver<String>) {
        let (tx, rx) = sync_channel(QUEUE_MAX);
        let mut inner = self.lock();
        let id = inner.next_id;
        inner.next_id += 1;
        let client = Client {
            tx,
            subs: BTreeMap::new(),
            system: false,
            last_seen: Instant::now(),
        };
        inner.clients.insert(id, client);
        let server = ServerInfo {
            version: crate::VERSION.to_string(),
            pid: std::process::id(),
            started: inner.started.clone(),
        };
        inner.send(id, &ServerFrame::Welcome { v: VERSION, server });
        if !inner.live.is_empty() {
            let frame = ServerFrame::Live {
                sessions: inner.live.clone(),
            };
            inner.send(id, &frame);
        }
        (id, rx)
    }

    /// A client went away.
    pub fn disconnect(&self, id: u64) {
        self.lock().drop_client(id);
    }

    /// One frame from a client, as text. Unknown or bad frames are ignored.
    pub fn receive(&self, id: u64, text: &str) {
        let Some(frame) = parse_client(text) else {
            // the frame's type only: a frame may carry notes or a pane's settings
            let kind = serde_json::from_str::<Value>(text)
                .ok()
                .and_then(|v| v.get("type")?.as_str().map(str::to_string));
            tracing::debug!(client = id, kind = ?kind, "ignored a frame the hub cannot read");
            return;
        };
        let mut inner = self.lock();
        // a client the hub dropped (silent, too far behind) may still have frames on
        // their way: nothing is made for them, an entry nobody would release least of all
        // (review PRO-11)
        let Some(c) = inner.clients.get_mut(&id) else {
            return;
        };
        c.last_seen = Instant::now();
        // a user pane's SQL may run for seconds: only its permission is checked under the
        // lock (review PRO-6 = STO-6)
        if let ClientFrame::Query {
            pane,
            req,
            sql,
            params,
            limit,
        } = &frame
            && inner.pane_may_query(pane)
        {
            let path = crate::store::db_path(&inner.cfg.dirs.app);
            drop(inner);
            let answer =
                super::requests::pane_answer(&path, pane.clone(), *req, sql, params, *limit);
            self.lock().send(id, &answer);
            return;
        }
        // the project's file list runs `git ls-files` or walks the folder, which can take
        // long on a big tree: only the root is found under the lock (review PRO-6)
        if let ClientFrame::ProjectFiles { sub } = &frame {
            let Some(root) = inner.project_root(id, sub) else {
                return;
            };
            drop(inner);
            let (paths, truncated) = crate::project::files(&root);
            let frame = ServerFrame::ProjectFiles {
                sub: sub.clone(),
                root: root.to_string_lossy().into_owned(),
                paths,
                truncated,
            };
            self.lock().send(id, &frame);
            return;
        }
        // a turn no longer in memory is read again from the log on a worker, which sends
        // the answer itself: a big turn, or a log that is slow to open, never holds the
        // hub (review PRO-6)
        if let ClientFrame::History { sub, turn } = &frame
            && let Some(plan) = inner.history_plan(id, sub, *turn)
        {
            let (done, wake) = (inner.history_tx.clone(), inner.wake_tx.clone());
            drop(inner);
            let (sub, turn) = (sub.clone(), *turn);
            // the answer is sent by the next tick, which the worker wakes
            let read = move || {
                let events = plan.run().events;
                let _ = done.send((id, sub, turn, events));
                let _ = wake.send(());
            };
            if let Err(e) = std::thread::Builder::new()
                .name("ccboard-history".into())
                .spawn(read)
            {
                tracing::warn!(error = %e, "cannot start a worker to read a turn again");
            }
            return;
        }
        // a search can scan the whole index and an export reads a whole archived log: only
        // the app folder is taken under the lock (review PRO-21). Without a database they
        // go on to `request`, which answers `no_store`
        if matches!(
            frame,
            ClientFrame::Search { .. } | ClientFrame::Export { .. }
        ) && inner.db.is_some()
        {
            let app = inner.cfg.dirs.app.clone();
            drop(inner);
            if let Some(answer) = super::requests::off_lock(&app, frame) {
                self.lock().send(id, &answer);
            }
            return;
        }
        // a new subscription's session is read to its end off the lock: the other clients
        // and the ticks go on meanwhile (review PRO-6)
        if let Some(build) = inner.prepare(id, &frame) {
            let wake = inner.wake_tx.clone();
            drop(inner);
            let built = build.run(wake);
            inner = self.lock();
            inner.install(built);
        }
        inner.handle(id, frame);
    }

    /// Follow what changed: poll every follower and send what is new.
    pub fn tick(&self) {
        self.tick_at(Instant::now());
    }

    /// [`Hub::tick`] with a given "now" (tests).
    pub fn tick_at(&self, now: Instant) {
        self.lock().tick(now);
    }

    /// Run until `stop` is dropped or sends: tick when a watched folder changes, and
    /// at least once a second (status heartbeat, new sessions, silent clients).
    pub fn run(&self, stop: &Receiver<()>) {
        loop {
            let woke = self
                .wake_rx
                .lock()
                .map(|rx| rx.recv_timeout(Duration::from_secs(1)));
            if let Ok(Ok(())) = &woke {
                while self.wake_rx.lock().is_ok_and(|rx| rx.try_recv().is_ok()) {}
            }
            self.tick();
            match stop.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                _ => return,
            }
        }
    }

    /// Turn recording (the archive and the index) on or off for every session followed now
    /// and later (the tray's "Recording" item). Replays are never recorded. The database
    /// stays open either way: it also holds the settings.
    pub fn set_recording(&self, on: bool) {
        self.lock().set_record(on);
    }

    /// Serve a pane from this folder as it is, with what it asks for allowed
    /// (`ccboard pane dev`, step 8.2).
    pub fn set_dev_pane(&self, folder: Option<std::path::PathBuf>) {
        self.lock().dev_pane = folder;
    }

    /// The folder of the pane being developed.
    pub fn dev_pane(&self) -> Option<std::path::PathBuf> {
        self.lock().dev_pane.clone()
    }

    /// A file of the pane being developed changed: every board reloads it.
    pub fn pane_changed(&self, id: &str) {
        let mut inner = self.lock();
        let ids: Vec<u64> = inner.clients.keys().copied().collect();
        let frame = ServerFrame::PaneReload { id: id.to_string() };
        for c in ids {
            inner.send(c, &frame);
        }
    }

    /// Keep settings changed outside the board (the tray's Recording and Launch at login)
    /// and send every board the settings as they are now, so an open Settings screen shows
    /// the change (owner's check, 2026-12-03). The values only: what they do (recording,
    /// the login item) the caller has done already.
    pub fn put_settings(&self, values: &BTreeMap<String, Value>) {
        let mut inner = self.lock();
        let Some(db) = inner.db.as_ref() else {
            return;
        };
        let now = crate::store::settings::put(db, values)
            .and_then(|()| crate::store::settings::get_all(db));
        let values = match now {
            Ok(values) => values,
            Err(e) => {
                tracing::warn!(error = %e, "cannot keep a setting from the tray");
                return;
            }
        };
        let frame = ServerFrame::Settings { values };
        let ids: Vec<u64> = inner.clients.keys().copied().collect();
        for c in ids {
            inner.send(c, &frame);
        }
    }

    /// Sweep the archive now with the retention settings (`archive_days`,
    /// `archive_max_mb`); the hub also does it once an hour. Returns the sessions removed.
    pub fn clean_now(&self) -> usize {
        self.lock().clean()
    }

    /// Whether the hub records.
    pub fn recording(&self) -> bool {
        self.lock().cfg.record
    }

    /// Wake the run loop (a frame arrived that needs a poll).
    pub fn wake(&self) {
        let _ = self.wake_tx.send(());
    }

    /// The number of followers alive (tests).
    pub fn followers(&self) -> usize {
        self.lock()
            .entries
            .values()
            .filter(|e| e.follower.is_some())
            .count()
    }

    /// Git is being read for some session; its frame comes on a later tick (review PRO-6).
    pub fn git_pending(&self) -> bool {
        self.lock().entries.values().any(|e| e.git_job.is_some())
    }

    /// The number of connected clients (tests).
    pub fn clients(&self) -> usize {
        self.lock().clients.len()
    }

    /// The heartbeat's facts now (what the debug log's heartbeat line says).
    pub fn beat(&self) -> Beat {
        self.lock().beat()
    }
}

/// The entry key for a subscription target.
fn key_of(target: &Target) -> String {
    match target {
        Target::Project(p) => format!("project:{}", p.display()),
        Target::Any => "any".into(),
        Target::Explicit(s) => format!("session:{s}"),
    }
}

/// An archived session's id that names a file inside the archive folder.
pub(super) fn safe_id(session: &str) -> bool {
    !session.is_empty() && !session.contains(['/', '\\']) && !session.contains("..")
}

/// Events in groups whose JSON stays under [`CHUNK_BYTES`].
pub fn chunks(events: &[Event]) -> Vec<Vec<Event>> {
    let mut out: Vec<Vec<Event>> = vec![Vec::new()];
    let mut size = 0;
    for e in events {
        let n = json_size(e);
        if size + n > CHUNK_BYTES && !out.last().is_some_and(Vec::is_empty) {
            out.push(Vec::new());
            size = 0;
        }
        size += n;
        out.last_mut().expect("never empty").push(e.clone());
    }
    out
}

/// A session to follow, read to its end off the hub's lock (review PRO-6).
struct Build {
    key: String,
    session: crate::follow::Session,
    dirs: Dirs,
    pace: Option<f64>,
    record: bool,
}

/// A follower caught up with its log, its watcher, and its recorder holding the archive.
struct Built {
    key: String,
    follower: Follower,
    recorder: Option<Recorder>,
    watcher: Option<notify::RecommendedWatcher>,
}

impl Build {
    /// Watch the folders, take the archive over and catch up with the log (slow for a big
    /// log or archive: never under the hub's lock).
    fn run(self, wake: Sender<()>) -> Built {
        let Self {
            key,
            session,
            dirs,
            pace,
            record,
        } = self;
        let log_dir = session.path.parent().map(PathBuf::from).unwrap_or_default();
        let sessions_dir = dirs.claude.join("sessions");
        let (watcher, all) = watch_into(
            &[
                log_dir.as_path(),
                sessions_dir.as_path(),
                dirs.app.as_path(),
            ],
            wake,
        );
        if !all {
            // a folder that does not exist yet (Claude's sessions folder) is normal
            tracing::debug!(dir = %log_dir.display(), watcher = watcher.is_some(), "not every folder is watched; the run loop still ticks every second");
        }
        let recorder = record.then(|| {
            let archive = crate::store::archive_dir(&dirs.app);
            let mut r = Recorder::new(&session.path, &session.session_id, &archive);
            // its own connection: the hub's stays behind the lock
            let conn = crate::store::db::open(&crate::store::db_path(&dirs.app)).ok();
            r.take_over(conn.as_ref());
            r
        });
        let mut follower = match pace {
            Some(speed) => Follower::with_tailer(session, &dirs, Options::default(), |p, _| {
                Tailer::paced(p, speed)
            }),
            None => Follower::new(session, &dirs, Options::default()),
        };
        follower.catch_up(); // before anyone is greeted, keeping no batch (9.7)
        Built {
            key,
            follower,
            recorder,
            watcher,
        }
    }
}

impl Inner {
    /// Recording on or off for every session followed now and later (the tray, and the
    /// board's settings since 3.6). Replays are never recorded.
    pub(super) fn set_record(&mut self, on: bool) {
        // `--no-record` holds whatever the settings or the tray say (review PRO-17)
        let on = on && !self.cfg.forced_off;
        self.cfg.record = on;
        let archive = crate::store::archive_dir(&self.cfg.dirs.app);
        for entry in self.entries.values_mut() {
            if !on {
                entry.recorder = None;
                entry.recorder_job = None;
                continue;
            }
            if entry.recorder.is_some() || entry.recorder_job.is_some() || entry.pace.is_some() {
                continue;
            }
            if let Some(f) = entry.follower.as_ref() {
                let s = f.session();
                entry.recorder = Some(Recorder::new(&s.path, &s.session_id, &archive));
            }
        }
    }

    /// Queue a frame for a client; a full queue drops the client.
    pub(super) fn send(&mut self, id: u64, frame: &ServerFrame) {
        let Ok(text) = serde_json::to_string(frame) else {
            return;
        };
        self.send_text(id, text);
    }

    /// A frame already serialized (the greeting makes its frames one at a time and keeps
    /// only their text, 9.7).
    fn send_text(&mut self, id: u64, text: String) {
        let full = match self.clients.get(&id) {
            Some(c) => matches!(
                c.tx.try_send(text),
                Err(TrySendError::Full(_) | TrySendError::Disconnected(_))
            ),
            None => false,
        };
        if full {
            self.drop_client(id);
        }
    }

    /// Every (client, sub name) subscribed to an entry.
    fn subscribers(&self, key: &str) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        for (id, c) in &self.clients {
            for (sub, k) in &c.subs {
                if k == key {
                    out.push((*id, sub.clone()));
                }
            }
        }
        out
    }

    /// Send a frame built for each subscriber of an entry (frames carry the sub name).
    fn broadcast(&mut self, key: &str, skip: Option<u64>, make: impl Fn(&str) -> ServerFrame) {
        for (id, sub) in self.subscribers(key) {
            if Some(id) != skip {
                let frame = make(&sub);
                self.send(id, &frame);
            }
        }
    }

    fn drop_client(&mut self, id: u64) {
        let Some(client) = self.clients.remove(&id) else {
            return;
        };
        tracing::debug!(
            client = id,
            "client gone (closed, silent, or too far behind)"
        );
        for key in client.subs.values() {
            self.release(key);
        }
    }

    /// A subscription to an entry ended.
    fn release(&mut self, key: &str) {
        let left = self.subscribers(key).len();
        if let (0, Some(entry)) = (left, self.entries.get_mut(key)) {
            entry.empty_since = Some(Instant::now());
        }
    }

    /// Post a test message to a webhook address (owner's note 31) on a thread of its own,
    /// so the hub never waits for the network, and answer that client with how it went.
    fn webhook_test(&mut self, id: u64, url: String) {
        let Some(tx) = self.clients.get(&id).map(|c| c.tx.clone()) else {
            return;
        };
        let shell = self.cfg.shell.clone();
        std::thread::spawn(move || {
            let frame = match shell.webhook_test(url.trim()) {
                Ok(status) => ServerFrame::WebhookTest {
                    ok: (200..300).contains(&status),
                    message: format!("sent ({status})"),
                },
                Err(message) => ServerFrame::WebhookTest { ok: false, message },
            };
            if let Ok(text) = serde_json::to_string(&frame) {
                // a closed window or a full queue loses the answer, nothing else
                let _ = tx.try_send(text);
            }
        });
    }

    fn handle(&mut self, id: u64, frame: ClientFrame) {
        match frame {
            ClientFrame::Ping => self.send(id, &ServerFrame::Pong),
            ClientFrame::WebhookTest { url } => self.webhook_test(id, url),
            ClientFrame::Log { what, data } => {
                tracing::debug!(target: "board", client = id, "{}", board_line(&what, &data));
            }
            ClientFrame::Subscribe {
                sub,
                project,
                session,
                any,
                history,
            } => self.subscribe(id, sub, project, session, any, history),
            ClientFrame::Unsubscribe { sub } => {
                let key = self.clients.get_mut(&id).and_then(|c| c.subs.remove(&sub));
                if let Some(key) = key {
                    self.release(&key);
                }
            }
            ClientFrame::Select {
                sub,
                turn,
                call,
                file,
                seq,
                src,
            } => {
                let Some(key) = self.key_for(id, &sub) else {
                    return;
                };
                let origin = format!("c{id}");
                // every entry on the same log: the app's `any`, a tab's project and a
                // pinned session id are one session (review PRO-10)
                let path = self
                    .follower_for(id, &sub)
                    .map(|f| f.session().path.clone());
                let keys: Vec<String> = match path {
                    Some(path) => self.entries_on(&path),
                    None => vec![key],
                };
                for key in keys {
                    self.broadcast(&key, Some(id), |s| ServerFrame::Select {
                        sub: s.to_string(),
                        turn,
                        call: call.clone(),
                        file: file.clone(),
                        seq,
                        src: src.clone(),
                        origin: origin.clone(),
                    });
                }
            }
            ClientFrame::Replay {
                sub,
                session,
                speed,
            } => self.replay(id, sub, &session, speed),
            ClientFrame::FileChange {
                sub,
                session,
                call_id,
                path,
            } => {
                let safe = safe_id(&session);
                let log =
                    crate::store::archive_dir(&self.cfg.dirs.app).join(format!("{session}.jsonl"));
                let found = if safe {
                    crate::store::change::change(&log, &call_id, &path)
                } else {
                    None
                };
                let note = match &found {
                    None => "the session's log is gone; only the index remembers this change",
                    Some(d) if d.is_empty() => "the change is not in the log any more",
                    Some(_) => "",
                };
                let files: Vec<Value> = found
                    .unwrap_or_default()
                    .into_iter()
                    .map(|d| {
                        let (added, removed) = (d.added(), d.removed());
                        let mut v = value(&d);
                        v["added"] = added.into();
                        v["removed"] = removed.into();
                        v
                    })
                    .collect();
                let frame = ServerFrame::FileChange {
                    sub,
                    session,
                    call_id,
                    path,
                    files: Value::Array(files),
                    note: note.into(),
                };
                self.send(id, &frame);
            }
            ClientFrame::TaskOutput { sub, task_id } => {
                // only a task of this session, from the path its log line named
                let Some(f) = self.follower_for(id, &sub) else {
                    return;
                };
                let Some(task) = f
                    .state()
                    .background
                    .all()
                    .iter()
                    .find(|t| t.task_id == task_id)
                else {
                    return;
                };
                let named = task.output_path.as_ref().map(PathBuf::from);
                let archived = named.as_ref().and_then(|p| p.file_name()).map(|name| {
                    crate::store::archive_dir(&self.cfg.dirs.app)
                        .join(&f.session().session_id)
                        .join("tasks")
                        .join(name)
                });
                let (lines, note) = crate::taskout::output(named.as_deref(), archived);
                let frame = ServerFrame::TaskOutput {
                    sub,
                    task_id,
                    lines,
                    note,
                };
                self.send(id, &frame);
            }
            ClientFrame::ReplayPause { sub, paused } => {
                let Some(key) = self.key_for(id, &sub) else {
                    return;
                };
                if let Some(f) = self.entries.get_mut(&key).and_then(|e| e.follower.as_mut()) {
                    f.set_paused(paused);
                }
                self.send_replay_state(&key);
            }
            ClientFrame::History { sub, turn } => self.history(id, &sub, turn),
            ClientFrame::StateGet { sub, slice } => self.state_get(id, &sub, &slice),
            // answered in `Hub::receive`, off the lock
            ClientFrame::ProjectFiles { .. } => {}
            ClientFrame::FileRead { sub, path } => {
                let Some(root) = self.project_root(id, &sub) else {
                    return;
                };
                let p = crate::project::preview(&root, Path::new(&path));
                let frame = ServerFrame::File {
                    sub,
                    path,
                    content: p.content,
                    note: p.note,
                };
                self.send(id, &frame);
            }
            ClientFrame::SystemOn { .. } | ClientFrame::SystemOff { .. } => {
                let on = matches!(frame, ClientFrame::SystemOn { .. });
                if let Some(c) = self.clients.get_mut(&id) {
                    c.system = on;
                }
            }
            ClientFrame::Panes => {
                let mut panes = crate::panes::list(&self.cfg.dirs.app);
                if let Some(dev) = self
                    .dev_pane
                    .as_deref()
                    .and_then(|f| crate::panes::dev(f).ok())
                {
                    panes.retain(|p| p.manifest.id != dev.manifest.id);
                    panes.push(dev);
                }
                let frame = ServerFrame::Panes {
                    panes: value(&panes),
                };
                self.send(id, &frame);
            }
            ClientFrame::Query {
                pane,
                req,
                sql,
                params,
                limit,
            } => {
                let frame = self.pane_query(pane, req, &sql, &params, limit);
                self.send(id, &frame);
            }
            // `hello` is the socket's own (checked before the hub sees the client), and
            // unknown types are ignored, with or without a database (review PRO-16)
            ClientFrame::Hello { .. } | ClientFrame::Unknown => {}
            other => self.request(id, other),
        }
    }

    /// The entries following the log at `path`, live or replayed.
    fn entries_on(&self, path: &Path) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, e)| {
                e.follower
                    .as_ref()
                    .is_some_and(|f| f.session().path == path)
            })
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub(super) fn key_for(&self, id: u64, sub: &str) -> Option<String> {
        self.clients.get(&id)?.subs.get(sub).cloned()
    }

    /// The follower of a client's subscription.
    pub(super) fn follower_for(&self, id: u64, sub: &str) -> Option<&Follower> {
        let key = self.key_for(id, sub)?;
        self.entries.get(&key)?.follower.as_ref()
    }

    fn subscribe(
        &mut self,
        id: u64,
        sub: String,
        project: Option<String>,
        session: Option<String>,
        any: Option<bool>,
        history: HistorySpec,
    ) {
        let target = self.target(project, session, any);
        let key = key_of(&target);
        if !self.entries.contains_key(&key) {
            let entry = self.new_entry(target);
            self.entries.insert(key.clone(), entry);
        }
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        if let Some(old) = client.subs.insert(sub.clone(), key.clone())
            && old != key
        {
            self.release(&old);
        }
        let entry = self.entries.get_mut(&key).expect("just inserted");
        entry.empty_since = None;
        if entry.follower.is_none() {
            self.locate(&key, Instant::now());
        }
        self.greet(id, &sub, &key, &history);
    }

    /// Point a client's subscription at an archived session played back at `speed`
    /// (0 = at once). Its own entry: another client's replay keeps its own pace.
    fn replay(&mut self, id: u64, sub: String, session: &str, speed: f64) {
        let path = crate::store::archive_dir(&self.cfg.dirs.app).join(format!("{session}.jsonl"));
        if !safe_id(session) || !path.is_file() {
            let e = error("no_archive", "no archived session with that id", Some(&sub));
            self.send(id, &e);
            return;
        }
        let key = format!("replay:{id}:{session}");
        // `prepare` made it fresh and read it (off the lock); this is the fallback
        if !self.entries.contains_key(&key) {
            let entry = self.replay_entry(&path, speed);
            self.entries.insert(key.clone(), entry);
        }
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        if let Some(old) = client.subs.insert(sub.clone(), key.clone())
            && old != key
        {
            self.release(&old);
        }
        if self.entries.get(&key).is_some_and(|e| e.follower.is_none()) {
            self.locate(&key, Instant::now());
        }
        self.greet(id, &sub, &key, &HistorySpec::default());
        self.send_replay_state(&key);
    }

    fn replay_entry(&self, path: &Path, speed: f64) -> Entry {
        let mut entry = self.new_entry(Target::Explicit(path.to_string_lossy().into_owned()));
        entry.pace = Some(speed.max(0.0));
        entry
    }

    /// What a subscription names: a session, any, a project, or the hub's project.
    fn target(
        &self,
        project: Option<String>,
        session: Option<String>,
        any: Option<bool>,
    ) -> Target {
        match (session, any, project) {
            (Some(s), _, _) => Target::Explicit(s),
            (None, Some(true), _) => Target::Any,
            (None, _, Some(p)) => Target::Project(PathBuf::from(p)),
            (None, _, None) => Target::Project(self.cfg.project.clone()),
        }
    }

    /// Before a `subscribe` or `replay` is handled: the entry it needs, and, when that
    /// entry has no follower yet, the session to read for it, off the lock.
    fn prepare(&mut self, id: u64, frame: &ClientFrame) -> Option<Build> {
        let key = match frame {
            ClientFrame::Subscribe {
                project,
                session,
                any,
                ..
            } => {
                let target = self.target(project.clone(), session.clone(), *any);
                let key = key_of(&target);
                if !self.entries.contains_key(&key) {
                    let entry = self.new_entry(target);
                    self.entries.insert(key.clone(), entry);
                }
                key
            }
            ClientFrame::Replay { session, speed, .. } => {
                let path =
                    crate::store::archive_dir(&self.cfg.dirs.app).join(format!("{session}.jsonl"));
                if !safe_id(session) || !path.is_file() {
                    return None; // `replay` answers with the error
                }
                // a replay starts over each time it is asked for
                let key = format!("replay:{id}:{session}");
                let entry = self.replay_entry(&path, *speed);
                self.entries.insert(key.clone(), entry);
                key
            }
            _ => return None,
        };
        let entry = self.entries.get(&key)?;
        if entry.follower.is_some() || entry.building {
            return None;
        }
        self.find(&key, Instant::now())
    }

    /// The project folder of a client's subscription (the session's working folder).
    fn project_root(&self, id: u64, sub: &str) -> Option<PathBuf> {
        let f = self.follower_for(id, sub)?;
        f.adapter().meta().cwd.as_ref().map(PathBuf::from)
    }

    fn new_entry(&self, target: Target) -> Entry {
        let project = match &target {
            Target::Project(p) => Some(p.to_string_lossy().into_owned()),
            _ => None,
        };
        Entry {
            locator: Locator::new(self.cfg.dirs.clone(), target),
            follower: None,
            recorder: None,
            _watcher: None,
            last_status: None,
            status_sent: None,
            next_locate: None,
            empty_since: None,
            skipped_sent: 0,
            owner: false,
            project,
            git_due: true,
            git_at: None,
            git_job: None,
            building: false,
            recorder_job: None,
            pace: None,
            replay_sent: None,
            asked: None,
        }
    }

    /// Look for the entry's session and, when it changed, read the new one to its end and
    /// follow it, all under the lock. True on a switch. Only a fallback: subscriptions and
    /// ticks read a new session off the lock (`prepare`, `spawn_build`).
    fn locate(&mut self, key: &str, now: Instant) -> bool {
        let Some(build) = self.find(key, now) else {
            return false;
        };
        let had = self.entries.get(key).is_some_and(|e| e.follower.is_some());
        let built = build.run(self.wake_tx.clone());
        self.install(built) && had
    }

    /// Ask the entry's locator for its session: what to build when it is a new one. The
    /// entry counts as building until [`Inner::install`].
    fn find(&mut self, key: &str, now: Instant) -> Option<Build> {
        let (dirs, record) = (self.cfg.dirs.clone(), self.cfg.record);
        let entry = self.entries.get_mut(key)?;
        entry.next_locate = Some(now + LOCATE_EVERY);
        if entry.building {
            return None;
        }
        let session = entry.locator.poll()?;
        if entry
            .follower
            .as_ref()
            .is_some_and(|f| f.session().path == session.path)
        {
            return None;
        }
        entry.building = true;
        Some(Build {
            key: key.to_string(),
            session,
            dirs,
            pace: entry.pace,
            record: record && entry.pace.is_none(),
        })
    }

    /// A tick found a new session: read it on a worker, installed on a later tick.
    fn spawn_build(&self, build: Build) {
        let (tx, wake) = (self.built_tx.clone(), self.wake_tx.clone());
        let spawned = std::thread::Builder::new()
            .name("ccboard-follow".into())
            .spawn(move || {
                let _ = tx.send(build.run(wake.clone()));
                let _ = wake.send(());
            });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "cannot start a worker to read a session");
        }
    }

    /// Follow what a worker read. False when the entry is gone or already follows it.
    fn install(&mut self, built: Built) -> bool {
        let Some(entry) = self.entries.get_mut(&built.key) else {
            return false;
        };
        entry.building = false;
        let path = &built.follower.session().path;
        if entry
            .follower
            .as_ref()
            .is_some_and(|f| f.session().path == *path)
        {
            return false;
        }
        tracing::info!(
            session = %built.follower.session().session_id,
            switched = entry.follower.is_some(),
            "following a session"
        );
        entry._watcher = built.watcher;
        // recording may have been turned off while the worker read
        entry.recorder = built.recorder.filter(|_| self.cfg.record);
        entry.recorder_job = None;
        entry.follower = Some(built.follower);
        entry.git_job = None;
        entry.last_status = None;
        entry.skipped_sent = 0;
        entry.owner = false;
        true
    }

    /// Everything a new subscription needs, in order: the session, its history in
    /// chunks, every slice, the status.
    fn greet(&mut self, id: u64, sub: &str, key: &str, history: &HistorySpec) {
        let Some(entry) = self.entries.get(key) else {
            return;
        };
        let Some(f) = entry.follower.as_ref() else {
            let frame = ServerFrame::NoSession {
                sub: sub.into(),
                project: entry.project.clone(),
                recent: recent_projects(&self.cfg.dirs.claude, 3),
            };
            self.send(id, &frame);
            return;
        };
        // each frame is serialized as it is made, so the page's events live only until
        // their chunk's text exists (9.7: the whole page and every frame were held at once)
        let mut texts: Vec<String> = Vec::new();
        let mut push = |frame: ServerFrame| {
            if let Ok(text) = serde_json::to_string(&frame) {
                texts.push(text);
            }
        };
        greeting(f, sub, history, false, &mut push);
        for frame in extras(entry, sub) {
            push(frame);
        }
        if let Some(status) = entry.last_status.clone() {
            push(with_sub(status, sub));
        }
        for text in texts {
            self.send_text(id, text);
        }
    }

    /// A history request for a turn no longer in memory: where to read it again (`Hub::
    /// receive` runs it off the lock). None when it is kept, or was never seen.
    fn history_plan(&self, id: u64, sub: &str, turn: u32) -> Option<RereadPlan> {
        let f = self.follower_for(id, sub)?;
        if f.events_of_turn(turn, None).is_some() {
            return None;
        }
        f.reread_plan(turn)
    }

    fn history(&mut self, id: u64, sub: &str, turn: u32) {
        let Some(f) = self.follower_for(id, sub) else {
            return;
        };
        // a turn to read again is answered in `Hub::receive`, off the lock; here what is
        // kept, or nothing for a turn never seen
        let events = f.events_of_turn(turn, None).unwrap_or_default();
        self.send_history(id, sub, turn, &events);
    }

    /// A history answer, in chunks (the board gathers them until one says no more).
    fn send_history(&mut self, id: u64, sub: &str, turn: u32, events: &[Event]) {
        let parts = chunks(events);
        let n = parts.len();
        // the board gathers the chunks until one says no more follow
        let frames: Vec<ServerFrame> = parts
            .into_iter()
            .enumerate()
            .map(|(i, events)| ServerFrame::Events {
                sub: sub.into(),
                events,
                replay: false,
                history: true,
                more: i + 1 < n,
                turn: Some(turn),
            })
            .collect();
        for frame in &frames {
            self.send(id, frame);
        }
    }

    fn state_get(&mut self, id: u64, sub: &str, slice: &str) {
        let Some(f) = self.follower_for(id, sub) else {
            return;
        };
        let snapshot = f.state().snapshot(slice);
        let frame = match snapshot {
            Some(snapshot) => ServerFrame::State {
                sub: sub.into(),
                slice: slice.into(),
                snapshot: Some(snapshot),
                delta: None,
                deltas: None,
            },
            None => error("no_slice", &format!("no slice named {slice:?}"), Some(sub)),
        };
        self.send(id, &frame);
    }

    fn tick(&mut self, now: Instant) {
        // turns read again on workers since the last tick (review PRO-6)
        while let Ok((id, sub, turn, events)) = self.history_rx.try_recv() {
            self.send_history(id, &sub, turn, &events);
        }
        let silent: Vec<u64> = self
            .clients
            .iter()
            .filter(|(_, c)| now.duration_since(c.last_seen) > SILENCE_MAX)
            .map(|(id, _)| *id)
            .collect();
        for id in silent {
            // the reason goes first; the socket then closes as for any dropped client
            // (review PRO-15)
            let why = error(
                "silent",
                "nothing heard from this client for a minute",
                None,
            );
            self.send(id, &why);
            self.drop_client(id);
        }
        let idle: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, e)| {
                e.empty_since
                    .is_some_and(|t| now.duration_since(t) > IDLE_CLOSE)
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in idle {
            self.entries.remove(&key);
        }
        let built: Vec<Built> = self.built_rx.try_iter().collect();
        for b in built {
            let key = b.key.clone();
            if self.install(b) {
                self.switched(&key);
            }
        }
        let keys: Vec<String> = self.entries.keys().cloned().collect();
        for key in keys {
            self.tick_entry(&key, now);
        }
        self.system_sample(now);
        self.live_sessions(now);
        self.heartbeat(now);
        match self.next_clean {
            None => self.next_clean = Some(now + CLEAN_FIRST),
            Some(t) if now >= t => {
                self.next_clean = Some(now + CLEAN_EVERY);
                self.clean();
            }
            Some(_) => {}
        }
    }

    /// The debug log's heartbeat, once a minute and only while the log is on (owner's note
    /// 20): the hub's side of what the board shows, so an empty board can be told from a
    /// hub with nothing to give or one still reading a long log. It only reads.
    fn heartbeat(&mut self, now: Instant) {
        if !tracing::enabled!(tracing::Level::DEBUG) || self.next_heartbeat.is_some_and(|t| now < t)
        {
            return;
        }
        self.next_heartbeat = Some(now + HEARTBEAT_EVERY);
        let beat = self.beat();
        tracing::debug!(
            clients = beat.clients,
            followers = beat.followers,
            rss_mb = beat.rss_mb,
            sessions = %beat
                .sessions
                .iter()
                .map(|s| format!("{}:log_mb={:.1}:behind_kb={}:events={}", s.id, s.log_mb, s.behind_kb, s.events))
                .collect::<Vec<_>>()
                .join(","),
            "heartbeat"
        );
    }

    /// The heartbeat's facts, read now.
    fn beat(&self) -> Beat {
        let sessions = self
            .entries
            .values()
            .filter_map(|e| {
                let f = e.follower.as_ref()?;
                let size = std::fs::metadata(&f.session().path).map_or(0, |m| m.len());
                Some(BeatSession {
                    id: f.session().session_id.clone(),
                    log_mb: size as f64 / 1e6,
                    behind_kb: size.saturating_sub(f.read_bytes()) / 1000,
                    events: f.history().count(),
                })
            })
            .collect::<Vec<_>>();
        Beat {
            clients: self.clients.len(),
            followers: sessions.len(),
            rss_mb: own_rss_mb(),
            sessions,
        }
    }

    /// Every Claude Code session running, once a second: sent to every client when the
    /// list changed (3.2). Never sent while there was none and still is none.
    fn live_sessions(&mut self, now: Instant) {
        if self.next_live.is_some_and(|t| now < t) {
            return;
        }
        self.next_live = Some(now + LOCATE_EVERY);
        let live = crate::follow::live_sessions(&self.cfg.dirs);
        if live == self.live {
            return;
        }
        self.live = live;
        // the hub's side of the board's following decisions (note 20): ids and states
        tracing::debug!(
            sessions = %self.live.iter().map(|s| format!("{}:{:?}", s.id, s.state)).collect::<Vec<_>>().join(","),
            "running sessions changed"
        );
        let frame = ServerFrame::Live {
            sessions: self.live.clone(),
        };
        let ids: Vec<u64> = self.clients.keys().copied().collect();
        for id in ids {
            self.send(id, &frame);
        }
    }

    /// Remove archived sessions past the retention settings. Only while recording (with
    /// recording off the archive is left as the user left it); `clean_archive` never
    /// takes a session a recorder holds or one updated in the last 24 hours, and keeps
    /// notes and bookmarks.
    fn clean(&mut self) -> usize {
        let Some(db) = self.db.as_ref().filter(|_| self.cfg.record) else {
            return 0;
        };
        let settings = crate::store::settings::get_all(db).unwrap_or_default();
        // a missing setting is PLAN 12's default; 0 or less means no limit
        let limit = |key: &str, default: f64| {
            let v = settings.get(key).and_then(Value::as_f64).unwrap_or(default);
            (v > 0.0).then_some(v)
        };
        let (days, max_mb) = (
            limit("archive_days", ARCHIVE_DAYS),
            limit("archive_max_mb", ARCHIVE_MAX_MB),
        );
        let dir = crate::store::archive_dir(&self.cfg.dirs.app);
        let gone =
            crate::store::archive::clean_archive(&dir, Some(db), days, max_mb, false, now_secs());
        if !gone.is_empty() {
            let bytes: u64 = gone.iter().map(|a| a.size).sum();
            tracing::info!(
                sessions = gone.len(),
                bytes,
                ?days,
                ?max_mb,
                "retention: archived sessions removed"
            );
        }
        gone.len()
    }

    fn tick_entry(&mut self, key: &str, now: Instant) {
        let due = self
            .entries
            .get(key)
            .is_some_and(|e| e.next_locate.is_none_or(|t| now >= t));
        // a new session is read on a worker; this one is followed until it is ready
        if due && let Some(build) = self.find(key, now) {
            self.spawn_build(build);
        }
        self.recorder_takeover(key);
        let first = self.first_on_session(key);
        let db = self.db.take();
        let entry = self.entries.get_mut(key).expect("key from the map");
        let Some(f) = entry.follower.as_mut() else {
            self.db = db;
            return;
        };
        let batch = f.poll();
        if let Some(r) = entry.recorder.as_mut().filter(|r| r.owner) {
            r.poll(db.as_ref());
        }
        self.db = db;
        if batch.reset {
            self.switched(key);
            return;
        }
        if batch
            .events
            .iter()
            .any(|e| matches!(e.body, EventBody::ToolResult(_)))
        {
            entry.git_due = true;
        }
        // one entry per session counts approvals and notifies (review PRO-10)
        let approved = Self::approved(entry, &batch.events).filter(|_| first);
        let notices = notifier(&mut self.notifiers, entry, first)
            .map_or_else(Vec::new, |n| n.events(&batch.events));
        self.send_batch(key, batch.events, batch.replay, batch.deltas);
        self.notify(key, notices);
        if let (Some((project, command)), true, Some(db)) =
            (approved, self.cfg.record, self.db.as_ref())
        {
            let at = crate::paths::now_secs();
            if let Err(e) =
                crate::store::settings::record_approval(db, project.as_deref(), &command, at)
            {
                tracing::warn!(error = %e, "an approval was not recorded");
            }
        }
        self.send_replay_state(key);
        self.refresh_git(key, now);
        self.send_status(key, now);
        self.send_extras(key);
    }

    /// A recorder without the archive's lock tries for it on a worker: taking it re-reads
    /// and re-indexes the whole archive (review STO-6). Back on a later tick.
    fn recorder_takeover(&mut self, key: &str) {
        let (app, record) = (self.cfg.dirs.app.clone(), self.cfg.record);
        let wake = self.wake_tx.clone();
        let Some(entry) = self.entries.get_mut(key) else {
            return;
        };
        let Some(path) = entry.follower.as_ref().map(|f| f.session().path.clone()) else {
            return;
        };
        if let Some((for_path, job)) = &entry.recorder_job {
            match job.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => entry.recorder_job = None,
                Ok(r) => {
                    let current = *for_path == path;
                    entry.recorder_job = None;
                    if current && record && entry.recorder.is_none() {
                        entry.recorder = Some(r);
                    }
                }
            }
            return;
        }
        if !entry.recorder.as_ref().is_some_and(Recorder::may_take_over) {
            return;
        }
        let Some(mut r) = entry.recorder.take() else {
            return;
        };
        let (tx, rx) = sync_channel(1);
        entry.recorder_job = Some((path, rx));
        let spawned = std::thread::Builder::new()
            .name("ccboard-record".into())
            .spawn(move || {
                let conn = crate::store::db::open(&crate::store::db_path(&app)).ok();
                r.take_over(conn.as_ref());
                let _ = tx.send(r);
                let _ = wake.send(());
            });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "cannot start a worker to take the archive over");
        }
    }

    /// A replay's state to its subscribers, when it changed (never for a live entry).
    fn send_replay_state(&mut self, key: &str) {
        let Some(entry) = self.entries.get_mut(key) else {
            return;
        };
        let (Some(speed), Some(state)) = (
            entry.pace,
            entry.follower.as_ref().and_then(|f| f.replay_state()),
        ) else {
            return;
        };
        if entry.replay_sent == Some(state) {
            return;
        }
        entry.replay_sent = Some(state);
        let (paused, done) = state;
        self.broadcast(key, None, |sub| ServerFrame::ReplayState {
            sub: sub.into(),
            speed,
            paused,
            done,
        });
    }

    /// Read git for the session's folder when something may have changed it, at most
    /// every [`GIT_EVERY`]; never while nothing happens (idle stays at 0 % CPU). Git runs
    /// on a worker (it can take seconds, or hang until its timeout): only applying what it
    /// read happens here, under the hub's lock (review PRO-6 = STA-2).
    fn refresh_git(&mut self, key: &str, now: Instant) {
        let wake = self.wake_tx.clone();
        let Some(entry) = self.entries.get_mut(key) else {
            return;
        };
        let Some(f) = entry.follower.as_mut() else {
            return;
        };
        if let Some((path, job)) = &entry.git_job {
            let read = match job.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
                // a read for a log the entry no longer follows is dropped
                Ok(read) => (*path == f.session().path).then_some(read),
            };
            entry.git_job = None;
            if let Some(read) = read {
                let deltas = f.state_mut().git.apply_read(read);
                self.send_batch(key, Vec::new(), false, deltas);
            }
            return;
        }
        let recent = entry.git_at.is_some_and(|t| now < t + GIT_EVERY);
        if !entry.git_due || recent || f.replaying() {
            return;
        }
        let Some(root) = f.adapter().meta().cwd.clone() else {
            return;
        };
        entry.git_due = false;
        entry.git_at = Some(now);
        let since = f.state().git.since.clone();
        let (tx, rx) = sync_channel(1);
        entry.git_job = Some((f.session().path.clone(), rx));
        let spawned = std::thread::Builder::new()
            .name("ccboard-git".into())
            .spawn(move || {
                let _ = tx.send(GitRead::read(Path::new(&root), since.as_deref()));
                let _ = wake.send(());
            });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "git: cannot start a worker");
        }
    }

    /// The entry's session changed (or its log was replaced): greet every subscriber again.
    fn switched(&mut self, key: &str) {
        let Some(entry) = self.entries.get(key) else {
            return;
        };
        let Some(f) = entry.follower.as_ref() else {
            return;
        };
        let subs = self.subscribers(key);
        let frames: Vec<(u64, Vec<String>)> = subs
            .iter()
            .map(|(id, sub)| {
                let mut texts: Vec<String> = Vec::new();
                let mut push = |frame: ServerFrame| {
                    if let Ok(text) = serde_json::to_string(&frame) {
                        texts.push(text);
                    }
                };
                greeting(f, sub, &HistorySpec::default(), true, &mut push);
                for frame in extras(entry, sub) {
                    push(frame);
                }
                (*id, texts)
            })
            .collect();
        // what they were told; `send_extras` sends only what changes after this
        if let Some(entry) = self.entries.get_mut(key) {
            entry.skipped_sent = entry
                .follower
                .as_ref()
                .map_or(0, |f| f.adapter().skipped().total());
            entry.owner = entry.recorder.as_ref().is_some_and(|r| r.owner);
        }
        for (id, texts) in frames {
            for text in texts {
                self.send_text(id, text);
            }
        }
    }

    fn send_batch(&mut self, key: &str, events: Vec<Event>, replay: bool, deltas: Vec<Delta>) {
        if !events.is_empty() {
            for chunk in chunks(&events) {
                self.broadcast(key, None, |sub| ServerFrame::Events {
                    sub: sub.into(),
                    events: chunk.clone(),
                    replay,
                    history: false,
                    more: false,
                    turn: None,
                });
            }
        }
        // a slice's changes of this tick in one frame, slices in the order they changed
        let mut slices: Vec<(&'static str, Vec<WireDelta>)> = Vec::new();
        for d in coalesce(deltas) {
            let op = WireDelta { op: d.op };
            match slices.iter_mut().find(|(s, _)| *s == d.slice) {
                Some((_, ops)) => ops.push(op),
                None => slices.push((d.slice, vec![op])),
            }
        }
        for (slice, mut ops) in slices {
            let (delta, deltas) = match ops.len() {
                1 => (ops.pop(), None),
                _ => (None, Some(ops)),
            };
            self.broadcast(key, None, |sub| ServerFrame::State {
                sub: sub.into(),
                slice: slice.to_string(),
                snapshot: None,
                delta: delta.clone(),
                deltas: deltas.clone(),
            });
        }
    }

    fn send_status(&mut self, key: &str, now: Instant) {
        let shell = self.cfg.shell.clone();
        let tray = self.tray_owner();
        // the idle reminder's setting, read on the 5 s heartbeat only (phase 9.2a)
        let heartbeat = self.entries.get(key).is_some_and(|e| {
            e.status_sent
                .is_none_or(|t| now.duration_since(t) >= STATUS_EVERY)
        });
        let idle_minutes = if heartbeat {
            self.setting_u64(super::notify::IDLE_MINUTES)
        } else {
            0
        };
        let first = self.first_on_session(key);
        let Some(entry) = self.entries.get_mut(key) else {
            return;
        };
        let Some(f) = entry.follower.as_ref() else {
            return;
        };
        let live = f.live().cloned().unwrap_or_default();
        let frame = ServerFrame::Status {
            sub: String::new(),
            state: live.state,
            detail: live.detail.clone(),
            since: live.since,
            doing: f.doing(),
        };
        let call = f.waiting_on();
        let turn = f.adapter().meta().turns;
        let changed = entry.last_status.as_ref() != Some(&frame);
        let due = entry
            .status_sent
            .is_none_or(|t| now.duration_since(t) >= STATUS_EVERY);
        if !changed && !due {
            return;
        }
        let mut notices = Vec::new();
        // the tray shows the newest live session, never a replay (review B.11), on each
        // status frame so its elapsed time moves (phase 9.2c)
        if tray.as_deref() == Some(key) {
            shell.set_tray(&tray_info(f, &live));
        }
        // a permission prompt for a call: if its result comes and was not denied, the user
        // approved it by hand (phase 9.3b)
        if live.state == crate::follow::LiveState::NeedsApproval && call.is_some() {
            entry.asked = call.clone();
        }
        // also unchanged: a new prompt's call id is not in the frame (review PRO-13)
        if let Some(n) = notifier(&mut self.notifiers, entry, first) {
            notices.extend(n.status(live.state, call.as_deref(), live.since, turn));
        }
        if idle_minutes > 0 {
            let now_ms = (crate::paths::now_secs() * 1000.0) as i64;
            if let Some(n) = notifier(&mut self.notifiers, entry, first) {
                notices.extend(n.idle(live.state, live.since, now_ms, idle_minutes, turn));
            }
        }
        entry.last_status = Some(frame.clone());
        entry.status_sent = Some(now);
        self.broadcast(key, None, |sub| with_sub(frame.clone(), sub));
        self.notify(key, notices);
    }

    /// A whole-number setting, 0 when unset or not a number.
    fn setting_u64(&self, key: &str) -> u64 {
        self.db
            .as_ref()
            .and_then(|c| crate::store::settings::get_all(c).ok())
            .and_then(|s| s.get(key).and_then(Value::as_f64))
            .map_or(0, |v| v.max(0.0) as u64)
    }

    /// A Bash command the user approved by hand: the prompt asked about it, and its
    /// result came without a denial. (project, command); never for a replay.
    fn approved(entry: &mut Entry, events: &[Event]) -> Option<(Option<String>, String)> {
        let id = entry.asked.clone()?;
        let result = events.iter().find_map(|e| match &e.body {
            EventBody::ToolResult(r) if r.tool_use_id == id => Some(r),
            _ => None,
        })?;
        entry.asked = None;
        let f = entry.follower.as_ref()?;
        if entry.pace.is_some()
            || f.replaying()
            || result.error_kind == crate::model::ErrorKind::Denied
        {
            return None;
        }
        let command = f.state().calls.get(&id)?.command.clone()?;
        Some((f.adapter().meta().cwd.clone(), command))
    }

    /// The live entry whose log changed last: the only one that moves the tray, so two
    /// boards on two sessions do not fight over it (review.md B.11). Replays never do.
    fn tray_owner(&self) -> Option<String> {
        self.entries
            .iter()
            .filter(|(_, e)| e.pace.is_none())
            .filter_map(|(k, e)| {
                Some((k, crate::paths::mtime(&e.follower.as_ref()?.session().path)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k.clone())
    }

    /// The entry is the first live one following its log: the one that notifies and
    /// counts approvals for that session (review PRO-10).
    fn first_on_session(&self, key: &str) -> bool {
        let Some(path) = self
            .entries
            .get(key)
            .and_then(|e| e.follower.as_ref())
            .map(|f| &f.session().path)
        else {
            return false;
        };
        self.entries
            .iter()
            .filter(|(_, e)| e.pace.is_none())
            .find(|(_, e)| {
                e.follower
                    .as_ref()
                    .is_some_and(|f| f.session().path == *path)
            })
            .is_some_and(|(k, _)| k == key)
    }

    /// System notifications through the shell, unless their setting is off (PLAN 12),
    /// held during quiet hours (phase 9.2d). Called with none on the status heartbeat, so
    /// what was held goes out once the quiet hours end.
    fn notify(&mut self, key: &str, notices: Vec<Notice>) {
        let Some(entry) = self.entries.get(key) else {
            return;
        };
        let Some(session) = entry
            .follower
            .as_ref()
            .map(|f| f.session().session_id.clone())
        else {
            return;
        };
        let holding = self.notifiers.get(&session).is_some_and(Notifier::holding);
        if notices.is_empty() && !holding {
            return;
        }
        let settings = self
            .db
            .as_ref()
            .and_then(|c| crate::store::settings::get_all(c).ok())
            .unwrap_or_default();
        let webhook = settings
            .get("webhook_url")
            .and_then(|v| v.as_str())
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
        let state = entry
            .follower
            .as_ref()
            .and_then(|f| f.live())
            .map(|l| serde_json::to_value(l.state).ok())
            .and_then(|v| v.and_then(|v| v.as_str().map(str::to_string)));
        for n in &notices {
            // the webhook gets every event (step 6.2); the notify.* settings are the
            // system notifications' own
            if let Some(url) = webhook {
                self.cfg.shell.alert(&crate::shell::Alert {
                    event: n.kind.event(),
                    session: session.clone(),
                    turn: n.turn,
                    state: match n.kind {
                        super::notify::Kind::Approval => "needs_approval".into(),
                        super::notify::Kind::Question => "needs_input".into(),
                        super::notify::Kind::Finished => "your_turn".into(),
                        super::notify::Kind::Finding
                        | super::notify::Kind::Idle
                        | super::notify::Kind::Task
                        | super::notify::Kind::Away => {
                            state.clone().unwrap_or_else(|| "working".into())
                        }
                    },
                    kind: n.finding,
                    url: url.to_string(),
                });
            }
        }
        let shown: Vec<Notice> = notices
            .into_iter()
            .filter(|n| settings.get(n.kind.setting()) != Some(&Value::Bool(false)))
            .collect();
        let text = |k: &str| settings.get(k).and_then(Value::as_str).unwrap_or("");
        let quiet = super::notify::Quiet::parse(
            text(super::notify::QUIET_FROM),
            text(super::notify::QUIET_TO),
        );
        let Some(n) = self.notifiers.get_mut(&session) else {
            return;
        };
        for n in n.quiet(shown, quiet, local_minute()) {
            self.cfg.shell.notify(&n.title, &n.body, &session, n.turn);
        }
    }

    /// The recorder's state and the drift counters, when they changed.
    fn send_extras(&mut self, key: &str) {
        let Some(entry) = self.entries.get_mut(key) else {
            return;
        };
        let Some(f) = entry.follower.as_ref() else {
            return;
        };
        let skipped = f.adapter().skipped();
        let shapes = skipped.shapes();
        let (total, counts) = (
            skipped.total(),
            skipped
                .most_common()
                .into_iter()
                .collect::<BTreeMap<_, _>>(),
        );
        // no recorder (recording turned off) is "off" (review PRO-1)
        let recorder = entry
            .recorder
            .as_ref()
            .map_or((false, None), |r| (r.owner, r.stopped.clone()));
        let owner_changed = recorder.0 != entry.owner;
        let skipped_changed = total != entry.skipped_sent;
        entry.skipped_sent = total;
        entry.owner = recorder.0;
        if skipped_changed {
            self.broadcast(key, None, |sub| ServerFrame::Skipped {
                sub: sub.into(),
                counts: counts.clone(),
                shapes: shapes.clone(),
            });
        }
        if owner_changed {
            let (on, stopped) = recorder;
            self.broadcast(key, None, |sub| ServerFrame::Recorder {
                sub: sub.into(),
                on,
                stopped: stopped.clone(),
            });
        }
    }

    fn system_sample(&mut self, now: Instant) {
        let wanted: Vec<(u64, Vec<String>)> = self
            .clients
            .iter()
            .filter(|(_, c)| c.system)
            .map(|(id, c)| (*id, c.subs.keys().cloned().collect()))
            .collect();
        if wanted.is_empty() {
            self.system = None;
            self.next_system = None;
            return;
        }
        if self.next_system.is_some_and(|t| now < t) {
            return;
        }
        self.next_system = Some(now + Duration::from_secs(1));
        let sample = super::system::sample(
            self.system.get_or_insert_with(sysinfo::System::new),
            &self.cfg.dirs.claude,
        );
        for (id, subs) in wanted {
            for sub in subs {
                self.send(
                    id,
                    &ServerFrame::System {
                        sub,
                        sample: sample.clone(),
                    },
                );
            }
        }
    }
}

/// The frames that greet a subscription: session, history chunks, slices.
/// The greeting's frames, handed to `emit` one at a time: the session, the first page in
/// chunks, every slice. The page is cloned from the ring one chunk at a time, never whole
/// (9.7: two copies of the page and every frame were held until all were sent).
fn greeting(
    f: &Follower,
    sub: &str,
    history: &HistorySpec,
    switched: bool,
    emit: &mut dyn FnMut(ServerFrame),
) {
    let s = f.session();
    let meta = f.adapter().meta().clone();
    let info = SessionInfo {
        id: s.session_id.clone(),
        path: s.path.to_string_lossy().into_owned(),
        cwd: meta.cwd.clone(),
        project: meta.cwd.clone(),
        title: meta.title.clone(),
        started: meta.started.clone(),
    };
    emit(ServerFrame::Session {
        sub: sub.into(),
        session: info,
        meta,
        switched,
    });
    let kept = f.kept();
    // (events, whether the page may grow to its oldest turn's start)
    let (wanted, whole_turn) = match history {
        HistorySpec::Named(n) if n == "tail" => (0, false),
        HistorySpec::Count(n) => (usize::try_from(*n).unwrap_or(usize::MAX), false),
        _ => (FIRST_PAGE, true),
    };
    let mut skip = kept.saturating_sub(wanted);
    // the first page starts on its oldest turn's first event, so that turn is whole on the
    // board (review PRO-4): at most one turn more; an exact count stays exact
    if whole_turn
        && skip > 0
        && let Some(turn) = f.history().nth(skip).map(|e| e.turn)
        && let Some(start) = f.history().position(|e| e.turn >= turn)
    {
        skip = skip.min(start);
    }
    let tail_seq = f.history().last().map_or(0, |e| e.seq);
    // what was left out: the ring's older events and those it already dropped
    let before = skip as u64 + f.dropped();
    // the page in chunks whose JSON stays under CHUNK_BYTES (as `chunks` cuts them): each
    // chunk is cloned from the ring, emitted, and gone before the next is made
    let mut chunk: Vec<Event> = Vec::new();
    let mut size = 0;
    for e in f.history().skip(skip) {
        let n = json_size(e);
        if size + n > CHUNK_BYTES && !chunk.is_empty() {
            emit(ServerFrame::Snapshot {
                sub: sub.into(),
                events: std::mem::take(&mut chunk),
                more: true,
                tail_seq,
                before: None,
            });
            size = 0;
        }
        size += n;
        chunk.push(e.clone());
    }
    emit(ServerFrame::Snapshot {
        sub: sub.into(),
        events: chunk,
        more: false,
        tail_seq,
        before: Some(before),
    });
    for slice in SLICES {
        let snapshot = f.state().snapshot(slice);
        emit(ServerFrame::State {
            sub: sub.into(),
            slice: slice.into(),
            snapshot,
            delta: None,
            deltas: None,
        });
    }
}

/// The notifier of a live entry's session, when the entry is the first on it and has
/// caught up with its log; none for a replay or while the log's earlier lines are read
/// (no notifications for the past).
fn notifier<'a>(
    notifiers: &'a mut BTreeMap<String, Notifier>,
    entry: &Entry,
    first: bool,
) -> Option<&'a mut Notifier> {
    let f = entry.follower.as_ref()?;
    if !first || entry.pace.is_some() || f.replaying() {
        return None;
    }
    Some(notifiers.entry(f.session().session_id.clone()).or_default())
}

/// The drift counters and the recorder's state as they are now, for a board greeted on an
/// entry (review PRO-1): otherwise they go out only when they change.
fn extras(entry: &Entry, sub: &str) -> Vec<ServerFrame> {
    let Some(f) = entry.follower.as_ref() else {
        return Vec::new();
    };
    let skipped = f.adapter().skipped();
    let mut out = vec![ServerFrame::Skipped {
        sub: sub.into(),
        counts: skipped.most_common().into_iter().collect(),
        shapes: skipped.shapes(),
    }];
    if let Some(r) = entry.recorder.as_ref() {
        out.push(ServerFrame::Recorder {
            sub: sub.into(),
            on: r.owner,
            stopped: r.stopped.clone(),
        });
    }
    out
}

/// The local minute of the day (quiet hours, phase 9.2d): the machine's own offset, read
/// here and nowhere else; the notifier takes it as a parameter.
fn local_minute() -> u32 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    now.hour() * 60 + now.minute()
}

/// The tray's glance at a session (phase 9.2c): no command, no question text.
fn tray_info(f: &Follower, live: &crate::follow::LiveStatus) -> crate::shell::TrayInfo {
    use crate::shell::Waiting;
    let waiting = match live.state {
        crate::follow::LiveState::NeedsApproval => Some(Waiting::Approval),
        crate::follow::LiveState::NeedsInput => {
            let open = f.state().questions.open.last();
            let options = open
                .and_then(|q| q.questions.first())
                .and_then(|q| q.get("options"))
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            Some(Waiting::Question { options })
        }
        _ => None,
    };
    let project = f
        .adapter()
        .meta()
        .cwd
        .as_deref()
        .and_then(|c| std::path::Path::new(c).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    crate::shell::TrayInfo {
        state: live.state,
        since: live.since,
        project,
        turn: f.adapter().meta().turns,
        waiting,
    }
}

/// Keep only the last change per (slice, key): during a burst the board needs the
/// newest value, not every step. A key keeps the place of its first change, so new list
/// entries reach the board in the order they came (review PRO-2); a `Set` replaces every
/// earlier change of its slice. Linear in the number of deltas.
fn coalesce(deltas: Vec<Delta>) -> Vec<Delta> {
    let mut out: Vec<Option<Delta>> = Vec::with_capacity(deltas.len());
    let mut at: std::collections::HashMap<(&'static str, String), usize> =
        std::collections::HashMap::new();
    // each slice's places in `out` and their keys: a `Set` clears them, each at most once
    let mut of_slice: std::collections::HashMap<&'static str, Vec<(usize, Option<String>)>> =
        std::collections::HashMap::new();
    for d in deltas {
        let slice = d.slice;
        match op_key(&d.op) {
            Some(key) => match at.get(&(slice, key.clone())) {
                Some(&i) => out[i] = Some(d),
                None => {
                    at.insert((slice, key.clone()), out.len());
                    of_slice
                        .entry(slice)
                        .or_default()
                        .push((out.len(), Some(key)));
                    out.push(Some(d));
                }
            },
            None => {
                for (i, key) in of_slice.remove(slice).unwrap_or_default() {
                    out[i] = None;
                    if let Some(key) = key {
                        at.remove(&(slice, key));
                    }
                }
                of_slice.entry(slice).or_default().push((out.len(), None));
                out.push(Some(d));
            }
        }
    }
    out.into_iter().flatten().collect()
}

fn op_key(op: &crate::state::Op) -> Option<String> {
    match op {
        crate::state::Op::Upsert { key, .. } | crate::state::Op::Remove { key, .. } => {
            Some(key.clone())
        }
        crate::state::Op::Set { .. } => None,
    }
}

fn with_sub(frame: ServerFrame, sub: &str) -> ServerFrame {
    match frame {
        ServerFrame::Status {
            state,
            detail,
            since,
            doing,
            ..
        } => ServerFrame::Status {
            sub: sub.into(),
            state,
            detail,
            since,
            doing,
        },
        other => other,
    }
}

/// An `error` frame.
pub fn error(code: &str, message: &str, sub: Option<&str>) -> ServerFrame {
    ServerFrame::Error {
        code: code.into(),
        message: message.into(),
        sub: sub.map(str::to_string),
    }
}

/// A JSON value for any serializable reply.
pub(super) fn value(v: &impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}
