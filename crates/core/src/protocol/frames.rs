//! The JSON frames between the hub and its clients (PLAN Appendix B). Every frame has
//! `type`; frames that belong to a subscription carry `sub`. Unknown frame types and
//! unknown fields are ignored on both sides.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::follow::{LiveSession, LiveState};
use crate::model::{Event, SessionMeta};
use crate::state::Op;

/// The protocol version.
pub const VERSION: u32 = 1;

/// How much history a subscription wants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HistorySpec {
    /// `"all"` or `"tail"` (only new events).
    Named(String),
    /// The newest this many events.
    Count(u64),
}

impl Default for HistorySpec {
    fn default() -> Self {
        Self::Named("all".into())
    }
}

/// A frame from a client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientFrame {
    /// The first frame; a wrong token closes the connection with 4403.
    Hello {
        /// Protocol version.
        #[serde(default)]
        v: u32,
        /// The server's token.
        #[serde(default)]
        token: String,
        /// `board`, `cli` or `test`.
        #[serde(default)]
        client: String,
    },
    /// Follow a session.
    Subscribe {
        /// The subscription's name, chosen by the client.
        sub: String,
        /// A project folder; none means the server's folder.
        #[serde(default)]
        project: Option<String>,
        /// One specific session id or log path.
        #[serde(default)]
        session: Option<String>,
        /// The newest live session anywhere.
        #[serde(default)]
        any: Option<bool>,
        /// How much history to send first.
        #[serde(default)]
        history: HistorySpec,
    },
    /// Stop following.
    Unsubscribe {
        /// The subscription.
        sub: String,
    },
    /// The user selected something.
    Select {
        /// The subscription.
        sub: String,
        /// The turn.
        turn: u32,
        /// A call id.
        #[serde(default)]
        call: Option<String>,
        /// A file path.
        #[serde(default)]
        file: Option<String>,
        /// The log line of the clicked entry (null: the start of the turn).
        #[serde(default)]
        seq: Option<u64>,
        /// The pane it was clicked in (`commands`, `messages`, `turns`...).
        #[serde(default)]
        src: Option<String>,
    },
    /// The events of one turn no longer in the client's window.
    History {
        /// The subscription.
        sub: String,
        /// The turn.
        turn: u32,
    },
    /// A full snapshot of one slice.
    StateGet {
        /// The subscription.
        sub: String,
        /// The slice.
        slice: String,
    },
    /// The session's notes.
    NotesGet {
        /// The subscription.
        sub: String,
    },
    /// Replace the session's notes.
    NotesSet {
        /// The subscription.
        sub: String,
        /// The session the notes were typed for: refused unless `sub` follows it.
        session: String,
        /// The new notes.
        #[serde(default)]
        text: String,
    },
    /// The session's bookmarked turns.
    MarksGet {
        /// The subscription.
        sub: String,
    },
    /// Replace the session's bookmarked turns.
    MarksSet {
        /// The subscription.
        sub: String,
        /// The session the bookmarks were made in: refused unless `sub` follows it.
        session: String,
        /// The turns (bookmarks without a line).
        #[serde(default)]
        turns: Vec<i64>,
        /// Every bookmark with its line and label; when given, it replaces `turns`.
        #[serde(default)]
        marks: Option<Vec<MarkWire>>,
    },
    /// The saved layouts' names.
    LayoutsList,
    /// One layout.
    LayoutGet {
        /// Its name.
        name: String,
    },
    /// Save a layout.
    LayoutPut {
        /// Its name.
        name: String,
        /// The tree (PLAN 9.3); none is `null` (review PRO-19).
        #[serde(default)]
        tree: Value,
    },
    /// Delete a layout.
    LayoutDelete {
        /// Its name.
        name: String,
    },
    /// The settings the user changed.
    SettingsGet,
    /// Change settings (`null` resets one).
    SettingsPut {
        /// Setting → value.
        #[serde(default)]
        values: BTreeMap<String, Value>,
    },
    /// Archived sessions.
    Sessions {
        /// Only those whose title, folder or id contains this.
        #[serde(default)]
        query: Option<String>,
        /// Only those that started on this local day, `YYYY-MM-DD` (phase 9.3c).
        #[serde(default)]
        day: Option<String>,
    },
    /// The day view: per local day, sessions, turns, cost, time and tests (phase 9.3c).
    Days {
        /// Days back (366 when absent).
        #[serde(default)]
        since: Option<f64>,
    },
    /// Full-text search; with an empty query and a kind, the newest entries of that kind
    /// (phase 9.3a: the prompt library is `kind: "prompts"` with no query).
    Search {
        /// Words or a regular expression ("" with a kind: the newest).
        #[serde(default)]
        query: String,
        /// `prompts`, `commands`, `files`, `answers` or `notes`; absent: all.
        #[serde(default)]
        kind: Option<String>,
        /// At most this many hits.
        #[serde(default)]
        limit: Option<usize>,
    },
    /// The files of the session's project folder (the files pane).
    ProjectFiles {
        /// The subscription.
        sub: String,
    },
    /// One project file's text for the preview (inside the project folder only).
    FileRead {
        /// The subscription.
        sub: String,
        /// The file's path.
        path: String,
    },
    /// One change from an archived session (a history row's diff).
    FileChange {
        /// The subscription.
        sub: String,
        /// The archived session.
        session: String,
        /// The call that made the change.
        call_id: String,
        /// The file.
        path: String,
    },
    /// Other sessions that changed a file (the history pane).
    FileHistory {
        /// The subscription (its own session is left out).
        sub: String,
        /// The file's path.
        path: String,
        /// At most this many changes.
        #[serde(default)]
        limit: Option<usize>,
    },
    /// The commands approved by hand and the allow rules for them (phase 9.3b).
    Approvals {
        /// The subscription asking.
        sub: String,
        /// Over this many days (30 when absent).
        #[serde(default)]
        days: Option<f64>,
    },
    /// The installed user panes (step 8.1).
    Panes,
    /// Read-only SQL for a user pane whose install accepted the database (step 8.1).
    Query {
        /// The pane's id (its permission is checked here too).
        pane: String,
        /// Matches the answer to the question.
        #[serde(default)]
        req: u64,
        /// The statement (read-only, limited like `ccboard query`).
        sql: String,
        /// Its parameters, bound in order.
        #[serde(default)]
        params: Vec<String>,
        /// The most rows (default 50, at most 1,000).
        #[serde(default)]
        limit: Option<usize>,
    },
    /// Statistics.
    Stats {
        /// Days back.
        #[serde(default)]
        since: Option<f64>,
        /// Only this project.
        #[serde(default)]
        project: Option<String>,
    },
    /// Export a session.
    Export {
        /// The session id.
        session: String,
        /// `md`, `html`, `json` or `review`.
        format: String,
        /// Redact secrets (on by default).
        #[serde(default = "yes")]
        redact: bool,
        /// Whole outputs.
        #[serde(default)]
        full: bool,
        /// Only this turn (phase 9.3d).
        #[serde(default)]
        turn: Option<u32>,
    },
    /// Open an archived session as a subscription, replayed at a speed.
    Replay {
        /// The subscription to point at it ("main" when left out).
        #[serde(default = "main_sub")]
        sub: String,
        /// The session id.
        session: String,
        /// Times the original pace (0 = as fast as possible).
        #[serde(default)]
        speed: f64,
    },
    /// The last lines of a background task's output (the tasks pane, while expanded).
    TaskOutput {
        /// The subscription.
        sub: String,
        /// The task.
        task_id: String,
    },
    /// Pause or resume a replay (the space key).
    ReplayPause {
        /// The subscription showing the replay.
        sub: String,
        /// Pause (true) or resume (false).
        #[serde(default)]
        paused: bool,
    },
    /// Start system samples.
    SystemOn {
        /// The subscription.
        sub: String,
    },
    /// Stop system samples.
    SystemOff {
        /// The subscription.
        sub: String,
    },
    /// A native action through the Shell trait.
    Shell {
        /// `open_url`, `save` or `page` (a web page pane's webview); `pong` when done. The
        /// hub posts notifications itself: a client cannot (review.md B.10).
        action: String,
        /// The action's arguments.
        #[serde(default)]
        args: Value,
    },
    /// Keep the connection alive (every 20 s).
    Ping,
    /// A line for the debug log from the board: why it followed a session, asked, or let
    /// go (owner's note 20). Ids, counts and yes/no only; the hub keeps short scalar
    /// values and drops the rest ([`super::hub::board_line`]). No reply.
    Log {
        /// What happened ("live change", "lock", …).
        what: String,
        /// Its facts.
        #[serde(default)]
        data: serde_json::Map<String, Value>,
    },
    /// Post one test message to a webhook address and say how it went (owner's note 31:
    /// the webhook never reached the owner's phone). The server posts, never the core;
    /// the answer is `webhook_test`.
    WebhookTest {
        /// The address to try (the one typed, saved or not).
        url: String,
    },
    /// A frame type this server does not know (ignored).
    #[serde(other)]
    Unknown,
}

fn yes() -> bool {
    true
}

/// The server's facts in `welcome`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerInfo {
    /// The server's version.
    pub version: String,
    /// Its process id.
    pub pid: u32,
    /// When it started (ISO 8601 UTC).
    pub started: String,
}

/// Which session a subscription follows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    /// The session id.
    pub id: String,
    /// The log.
    pub path: String,
    /// The folder Claude Code runs in.
    pub cwd: Option<String>,
    /// The session's working folder (the same as `cwd`).
    pub project: Option<String>,
    /// The title.
    pub title: Option<String>,
    /// When it started.
    pub started: Option<String>,
}

/// One change to a slice, as sent in a `state` frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireDelta {
    /// What changed.
    #[serde(flatten)]
    pub op: Op,
}

/// A frame from the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerFrame {
    /// The answer to `hello`.
    Welcome {
        /// Protocol version.
        v: u32,
        /// The server.
        server: ServerInfo,
    },
    /// Which session a subscription follows; after `switched: true` the board resets.
    Session {
        /// The subscription.
        sub: String,
        /// The session.
        session: SessionInfo,
        /// The adapter's facts.
        meta: SessionMeta,
        /// It replaced another session.
        switched: bool,
    },
    /// No session yet for the project.
    #[serde(rename = "none")]
    NoSession {
        /// The subscription.
        sub: String,
        /// The project folder looked at.
        project: Option<String>,
        /// Folders of recently active sessions.
        recent: Vec<String>,
    },
    /// History, in chunks under 1 MB.
    Snapshot {
        /// The subscription.
        sub: String,
        /// The events.
        events: Vec<Event>,
        /// More chunks follow.
        more: bool,
        /// The newest event's seq so far.
        tail_seq: u64,
        /// On the last chunk only: the events older than this first page that the server
        /// still holds or can read again (9.7b); 0 when nothing was left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<u64>,
    },
    /// New events.
    Events {
        /// The subscription.
        sub: String,
        /// The events.
        events: Vec<Event>,
        /// Still catching up on the log's history.
        replay: bool,
        /// The answer to a `history` request.
        history: bool,
        /// More chunks of this `history` answer follow (a turn larger than one chunk);
        /// absent on the last one and on live events.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        more: bool,
        /// The turn a `history` answer is for, on every chunk, empty answers included
        /// (review PRO-9 = BRD-7); absent on live events.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        turn: Option<u32>,
    },
    /// Derived state: a whole slice or one change.
    State {
        /// The subscription.
        sub: String,
        /// The slice.
        slice: String,
        /// The whole slice.
        #[serde(skip_serializing_if = "Option::is_none")]
        snapshot: Option<Value>,
        /// One change.
        #[serde(skip_serializing_if = "Option::is_none")]
        delta: Option<WireDelta>,
        /// Several changes of one tick, in order: one frame per slice per tick, so a big
        /// poll never floods a client's queue (review PRO-14).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deltas: Option<Vec<WireDelta>>,
    },
    /// Claude's live status, on change and every 5 s.
    Status {
        /// The subscription.
        sub: String,
        /// The state.
        state: LiveState,
        /// Claude Code's detail when waiting.
        detail: Option<String>,
        /// Milliseconds since 1970 of the last change.
        since: Option<i64>,
        /// What Claude is running right now.
        doing: String,
    },
    /// Another client selected something.
    Select {
        /// The subscription.
        sub: String,
        /// The turn.
        turn: u32,
        /// A call id.
        call: Option<String>,
        /// A file path.
        file: Option<String>,
        /// The log line of the clicked entry.
        #[serde(default)]
        seq: Option<u64>,
        /// The pane it was clicked in.
        #[serde(default)]
        src: Option<String>,
        /// Which client it came from.
        origin: String,
    },
    /// The recorder's state.
    Recorder {
        /// The subscription.
        sub: String,
        /// This process records the session.
        on: bool,
        /// Why recording stopped.
        #[serde(skip_serializing_if = "Option::is_none")]
        stopped: Option<String>,
    },
    /// A system sample.
    System {
        /// The subscription.
        sub: String,
        /// CPU per core, memory, swap, load, Claude's CPU and RSS.
        sample: Value,
    },
    /// The adapter's drift counters, on change.
    Skipped {
        /// The subscription.
        sub: String,
        /// Kind → count.
        counts: BTreeMap<String, u64>,
        /// Kind → up to three example shapes: keys and JSON types, never values (9.5a).
        #[serde(default)]
        shapes: BTreeMap<String, Vec<String>>,
    },
    /// The session's notes.
    Notes {
        /// The subscription.
        sub: String,
        /// The notes.
        text: String,
    },
    /// The session's bookmarked turns.
    Marks {
        /// The subscription.
        sub: String,
        /// The bookmarked turns.
        turns: Vec<i64>,
        /// Every bookmark with its line and label.
        #[serde(default)]
        marks: Vec<MarkWire>,
    },
    /// The saved layouts' names.
    Layouts {
        /// The names.
        names: Vec<String>,
    },
    /// One layout.
    Layout {
        /// Its name.
        name: String,
        /// The tree, or null when there is none.
        tree: Value,
    },
    /// The settings the user changed.
    Settings {
        /// Setting → value.
        values: BTreeMap<String, Value>,
    },
    /// Archived sessions.
    Sessions {
        /// The rows.
        rows: Value,
    },
    /// Search hits.
    Search {
        /// The hits.
        hits: Value,
    },
    /// Reply to `task_output`.
    TaskOutput {
        /// The subscription.
        sub: String,
        /// The task.
        task_id: String,
        /// Its last lines (40 at most).
        lines: Vec<String>,
        /// "(archived copy)", "(no output yet)", why there is none, or "".
        note: String,
    },
    /// A replay's state: on start, on pause and resume, and when it reaches the end.
    ReplayState {
        /// The subscription showing the replay.
        sub: String,
        /// Times the original pace (0 = at once).
        speed: f64,
        /// Paused by the user.
        paused: bool,
        /// Every line was given out.
        done: bool,
    },
    /// Reply to `project_files`.
    ProjectFiles {
        /// The subscription.
        sub: String,
        /// The project folder.
        root: String,
        /// Absolute paths of its files.
        paths: Vec<String>,
        /// The list stopped at its limit.
        truncated: bool,
    },
    /// Reply to `file_read`.
    File {
        /// The subscription.
        sub: String,
        /// The file's path.
        path: String,
        /// Its text, or null when not shown.
        content: Option<String>,
        /// Why there is no text, or that it was cut.
        note: String,
    },
    /// Reply to `file_change`: the diffs, or none and a note when the log is gone.
    FileChange {
        /// The subscription.
        sub: String,
        /// The archived session.
        session: String,
        /// The call.
        call_id: String,
        /// The file.
        path: String,
        /// The diffs (the diffs slice's file shape).
        files: Value,
        /// Why there is no diff ("" when there is one).
        note: String,
    },
    /// Reply to `file_history`: the changes, newest session first.
    FileHistory {
        /// The subscription.
        sub: String,
        /// The file's path.
        path: String,
        /// The changes.
        rows: Value,
    },
    /// Statistics rows.
    Stats {
        /// The rows.
        rows: Value,
    },
    /// Reply to `days`: `[{day, sessions, turns, cost_usd, working_s, waiting_s,
    /// tests_passed, tests_failed}]`, oldest day first.
    Days {
        /// The rows.
        rows: Value,
    },
    /// Reply to `approvals`: `[{rule, example, count, last}]`, most often first.
    Approvals {
        /// The subscription.
        sub: String,
        /// The rows.
        rows: Value,
    },
    /// The installed user panes: each `{manifest, accepted}`.
    Panes {
        /// The panes.
        panes: Value,
    },
    /// A file of the pane being developed changed (`ccboard pane dev`): reload it.
    PaneReload {
        /// The pane.
        id: String,
    },
    /// The answer to a pane's `query`.
    Query {
        /// The pane.
        pane: String,
        /// The question's number.
        req: u64,
        /// `{columns, rows}`, or null on an error.
        result: Value,
        /// Why there is no result.
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// An export.
    Export {
        /// The session.
        session: String,
        /// The format.
        format: String,
        /// The suggested file name.
        name: String,
        /// The exported text.
        content: String,
    },
    /// Something went wrong; not fatal.
    Error {
        /// A short code (`bad_frame`, `no_session`, ...).
        code: String,
        /// What happened.
        message: String,
        /// The subscription, when it is about one.
        #[serde(skip_serializing_if = "Option::is_none")]
        sub: Option<String>,
    },
    /// The answer to `ping`.
    Pong,
    /// Every Claude Code session running now (3.2): the strip shows one row per session
    /// when there are several; on change, and on connecting when there are any.
    Live {
        /// The sessions, newest first.
        sessions: Vec<LiveSession>,
    },
    /// How a `webhook_test` went: the HTTP status, or the error (the address's secret
    /// parts never in it).
    WebhookTest {
        /// The post was answered with a 2xx status.
        ok: bool,
        /// What to show: "sent (200)", or the error.
        message: String,
    },
    /// A frame type this client does not know (ignored).
    #[serde(other)]
    Unknown,
}

/// A server frame from text (for clients and tests); unknown types come back as
/// [`ServerFrame::Unknown`].
pub fn parse_server(text: &str) -> Option<ServerFrame> {
    serde_json::from_str(text).ok()
}

/// A client frame from text, or `None` when it is not JSON or not an object. Unknown
/// types come back as [`ClientFrame::Unknown`]; unknown fields are ignored.
pub fn parse_client(text: &str) -> Option<ClientFrame> {
    let value: Value = serde_json::from_str(text).ok()?;
    value.get("type")?.as_str()?;
    serde_json::from_value(value).ok()
}

/// One bookmark on the wire (additions.md 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkWire {
    /// The turn.
    pub turn: i64,
    /// The log line of the bookmarked entry.
    #[serde(default)]
    pub line: Option<i64>,
    /// What it was about (the entry's first line).
    #[serde(default)]
    pub label: String,
}

fn main_sub() -> String {
    "main".into()
}

/// The `type` names of every client frame.
pub const CLIENT_TYPES: [&str; 37] = [
    "hello",
    "subscribe",
    "unsubscribe",
    "select",
    "history",
    "state_get",
    "notes_get",
    "notes_set",
    "marks_get",
    "marks_set",
    "layouts_list",
    "layout_get",
    "layout_put",
    "layout_delete",
    "settings_get",
    "settings_put",
    "sessions",
    "search",
    "project_files",
    "file_read",
    "file_change",
    "file_history",
    "stats",
    "days",
    "approvals",
    "panes",
    "query",
    "export",
    "replay",
    "task_output",
    "replay_pause",
    "system_on",
    "system_off",
    "shell",
    "ping",
    "log",
    "webhook_test",
];

/// The `type` names of every server frame.
pub const SERVER_TYPES: [&str; 35] = [
    "welcome",
    "session",
    "none",
    "snapshot",
    "events",
    "state",
    "status",
    "select",
    "recorder",
    "system",
    "skipped",
    "notes",
    "marks",
    "layouts",
    "layout",
    "settings",
    "sessions",
    "search",
    "task_output",
    "replay_state",
    "project_files",
    "file",
    "file_change",
    "file_history",
    "stats",
    "days",
    "approvals",
    "panes",
    "pane_reload",
    "query",
    "export",
    "error",
    "pong",
    "live",
    "webhook_test",
];
