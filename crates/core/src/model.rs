//! The events the adapter makes from log lines (PLAN Appendix A).
//!
//! Tool-agnostic: no knowledge of the log format here. On the wire an event is one flat
//! JSON object: the common fields plus the variant's fields plus `kind`, the variant name.
//! A variant's own `kind` field is written as `<variant>_kind` so it cannot clash with it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One parsed fact from the log, with the fields every event has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Prompt number this belongs to, from 1 (0 = before the first prompt).
    #[serde(default)]
    pub turn: u32,
    /// 1-based log line this came from; the same in every process.
    #[serde(default)]
    pub seq: u64,
    /// The log line's UTC timestamp, as written ("2026-11-24T15:14:19.928Z").
    #[serde(default)]
    pub ts: Option<String>,
    /// Emitted by a subagent, not the main conversation.
    #[serde(default)]
    pub sidechain: bool,
    /// The log line's `uuid`, when it has one.
    #[serde(default)]
    pub uuid: Option<String>,
    /// What happened; serialized as `kind` plus the variant's fields.
    #[serde(flatten)]
    pub body: EventBody,
}

/// The variants of [`Event`]. The `kind` field on the wire is the variant name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum EventBody {
    /// A prompt the user typed.
    UserPrompt(UserPrompt),
    /// Text Claude wrote.
    AssistantText(AssistantText),
    /// Claude's visible thinking (only when non-empty).
    Thinking(Thinking),
    /// A tool call Claude made.
    ToolCall(ToolCall),
    /// The result of a tool call.
    ToolResult(ToolResult),
    /// The to-do list as it stands after an update.
    TodoUpdate(TodoUpdate),
    /// A command or monitor that keeps running in the background.
    BackgroundStart(BackgroundStart),
    /// News about a background task.
    BackgroundEvent(BackgroundEvent),
    /// Token usage of one assistant message.
    Usage(Usage),
    /// Claude Code's running totals (a `cost-state` line).
    CostState(CostState),
    /// Something Claude has loaded: model, mode, skills, MCP servers and so on.
    ContextInfo(ContextInfo),
    /// Something worth a dim line: slash commands, interrupts, notifications.
    Notice(Notice),
    /// The conversation was compacted.
    Compaction(Compaction),
    /// Something a watcher noticed.
    Finding(Finding),
}

/// A prompt the user typed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPrompt {
    /// The prompt text.
    pub text: String,
    /// Typed while Claude was still working.
    pub queued: bool,
    /// Number of images attached to the prompt.
    pub images: u32,
}

/// Text Claude wrote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantText {
    /// The text.
    pub text: String,
    /// An answer (true) or a progress note written just before tool calls (false).
    pub r#final: bool,
    /// An API error surfaced as a synthetic assistant message.
    pub is_error: bool,
    /// The model that wrote it ("" when unknown).
    pub model: String,
}

impl Default for AssistantText {
    fn default() -> Self {
        Self {
            text: String::new(),
            r#final: true,
            is_error: false,
            model: String::new(),
        }
    }
}

/// Claude's visible thinking.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thinking {
    /// The thinking text, never empty.
    pub text: String,
}

/// A tool call Claude made.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolCall {
    /// The call id (`toolu_…`), matched by the result's `tool_use_id`.
    pub id: String,
    /// The tool's name (`Bash`, `Edit`, `mcp__server__tool`, ...).
    pub name: String,
    /// The tool's input, as logged.
    pub input: Value,
    /// One line that says what the call does, e.g. `$ uv run pytest -q`.
    pub summary: String,
    /// The log's `caller` field, when present.
    pub caller: Option<String>,
}

/// Why a tool result is an error.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorKind {
    /// A command exited non-zero.
    ExitCode,
    /// The user or a rule denied the call.
    Denied,
    /// The call itself was malformed (bad input, unknown tool).
    BadCall,
    /// Any other error.
    Other,
    /// Not an error.
    #[default]
    None,
}

/// The result of a tool call.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolResult {
    /// The id of the call this answers.
    pub tool_use_id: String,
    /// The result text as logged (a preview when the output was spilled to disk).
    pub content: String,
    /// The result is an error.
    pub is_error: bool,
    /// Why it is an error ([`ErrorKind::None`] when it is not).
    pub error_kind: ErrorKind,
    /// A non-zero exit that is not a failure, e.g. "No matches found".
    pub benign_nonzero: Option<String>,
    /// The subset of the log's `toolUseResult` the board uses (the `DATA_KEYS`).
    pub data: Map<String, Value>,
    /// Milliseconds between the call and the result, from log timestamps.
    pub duration_ms: Option<u64>,
    /// Where Claude Code spilled the full output, when it did; never read by the adapter.
    pub spilled_path: Option<PathBuf>,
    /// The name of the paired call, if it was seen.
    pub tool: Option<String>,
    /// The exit code of a Bash call, when known.
    pub exit_code: Option<i32>,
    /// The call was interrupted by the user.
    pub interrupted: bool,
    /// Number of images in the result.
    pub images: u32,
}

/// Which mechanism a to-do list came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TodoSource {
    /// The `TodoWrite` tool: every call carries the whole list.
    #[default]
    TodoWrite,
    /// The task tools (`TaskCreate`, `TaskUpdate`, ...): the list is built from updates.
    Tasks,
}

/// One item of the to-do list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TodoItem {
    /// The item's id, when the mechanism has one.
    pub id: Option<String>,
    /// What the item says.
    pub subject: String,
    /// `pending`, `in_progress` or `completed`, as logged.
    pub status: String,
    /// The task's `metadata.priority` (task tools only).
    pub priority: Option<i64>,
    /// The present-tense form shown while the item is in progress.
    pub active_form: Option<String>,
}

/// The to-do list as it stands after an update.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TodoUpdate {
    /// Every item of the list, in order.
    pub items: Vec<TodoItem>,
    /// Which mechanism the list came from.
    pub source: TodoSource,
    /// Carried over from the previous session by the hook; not yet recreated by Claude.
    pub carried: bool,
}

/// What kind of background task it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundKind {
    /// A Bash command running in the background.
    #[default]
    Bash,
    /// A monitor that streams events.
    Monitor,
    /// A subagent launched with `run_in_background`; its task id is the call's id
    /// (review LEAD-1).
    Agent,
}

/// A command or monitor that keeps running in the background.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundStart {
    /// The background task's id.
    pub task_id: String,
    /// The id of the tool call that started it.
    pub tool_use_id: String,
    /// Bash command or monitor (`background_kind` on the wire).
    #[serde(rename = "background_kind")]
    pub kind: BackgroundKind,
    /// The description, or the command's first line.
    pub label: String,
    /// The full command.
    pub command: String,
    /// Where the task writes its output, when known.
    pub output_path: Option<PathBuf>,
    /// Started normally and moved to the background after a timeout.
    pub moved: bool,
    /// Timestamp of the call that started it.
    pub started: Option<String>,
}

/// News about a background task: finished, failed, stopped, or a monitor event.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundEvent {
    /// The background task's id.
    pub task_id: String,
    /// The call that started the task, when the notification names it
    /// (`<tool-use-id>`); a background agent's task is known by it (review LEAD-1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_use_id: Option<String>,
    /// `completed`, `failed`, `stopped`, `killed`, or none for a monitor event.
    pub status: Option<String>,
    /// The summary Claude Code wrote.
    pub text: String,
    /// A monitor's event text.
    pub event: String,
    /// The task's exit code, when known.
    pub exit_code: Option<i32>,
    /// Where the task wrote its output, when known.
    pub output_path: Option<PathBuf>,
}

/// Token usage of one assistant message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    /// Input tokens.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Tokens read from the prompt cache.
    pub cache_read: u64,
    /// Tokens written to the prompt cache.
    pub cache_create: u64,
    /// The model that answered.
    pub model: String,
}

/// Claude Code's running totals: what `/cost` shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CostState {
    /// Total cost of the session in US dollars.
    pub total_usd: f64,
    /// Lines added by Claude.
    pub lines_added: u64,
    /// Lines removed by Claude.
    pub lines_removed: u64,
    /// Per-model usage, as logged.
    pub model_usage: Map<String, Value>,
    /// Milliseconds spent waiting for the API.
    pub api_ms: u64,
    /// Wall-clock milliseconds of the session.
    pub wall_ms: u64,
}

/// What a [`ContextInfo`] is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContextKind {
    /// The model in use.
    #[default]
    Model,
    /// The mode (plan mode, auto mode, ...).
    Mode,
    /// The permission mode.
    Permission,
    /// The skills available.
    Skills,
    /// A skill Claude used.
    SkillUsed,
    /// The MCP servers connected.
    Mcp,
    /// The instruction files loaded (CLAUDE.md and the like).
    Instructions,
    /// The agents available.
    Agents,
    /// Facts about the environment.
    Environment,
}

/// Something Claude has loaded.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ContextInfo {
    /// What this is about (`context_kind` on the wire).
    #[serde(rename = "context_kind")]
    pub kind: ContextKind,
    /// A one-line description.
    pub text: String,
    /// The names added (skills, servers, files, ...).
    pub items: Vec<String>,
    /// The names removed.
    pub removed: Vec<String>,
}

/// Something worth a dim line.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notice {
    /// `command` (a slash command, or `! cmd` in bash mode), `command_output`,
    /// `task_notification`, `system_reminder`, `subagent_prompt` (a sidechain user
    /// line), `interrupt` (a user line), `interrupted`
    /// (a second result), `compact_summary`, `turn_duration` or `server_tool` (a tool
    /// the API runs itself, by name; `notice_kind` on the wire).
    #[serde(rename = "notice_kind")]
    pub kind: String,
    /// The text to show.
    pub text: String,
}

/// The conversation was compacted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compaction {
    /// `manual` or `auto`, as logged.
    pub trigger: Option<String>,
    /// Context tokens before compaction.
    pub pre_tokens: Option<u64>,
    /// Context tokens after compaction.
    pub post_tokens: Option<u64>,
}

/// What a watcher found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingKind {
    /// A dangerous command.
    #[default]
    Danger,
    /// A secret seen in the log.
    Secret,
    /// A claim no run backs up.
    Claim,
    /// Going round in circles: the same failure, edit or test run again and again.
    Loop,
}

/// How serious a finding is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingLevel {
    /// Needs the user's attention.
    #[default]
    Danger,
    /// Worth a look.
    Caution,
    /// For information only.
    Info,
}

/// The text of the follower's finding when a risky call's permission prompt opens: a
/// reminder of a finding already made, never a new one (review STA-15).
pub const AWAITING_APPROVAL: &str = "awaiting your approval";

/// Something a watcher noticed. Made by the follower, never by the adapter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finding {
    /// What was found (`finding_kind` on the wire).
    #[serde(rename = "finding_kind")]
    pub kind: FindingKind,
    /// How serious it is.
    pub level: FindingLevel,
    /// What to show; never the secret itself.
    pub text: String,
    /// More detail.
    pub detail: String,
    /// What it is about: the tool call's id for a risky command, a secret in a command,
    /// a file or an output, and a loop; the log line's `uuid` for a secret in a prompt
    /// and for a claim (review STA-18).
    pub call_id: Option<String>,
}

/// Facts about the whole session (from `Adapter::meta()`, not an event).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionMeta {
    /// The session id.
    pub session_id: Option<String>,
    /// The project's name (the last part of `cwd`).
    pub project: Option<String>,
    /// The folder Claude Code runs in.
    pub cwd: Option<String>,
    /// The session's title.
    pub title: Option<String>,
    /// The Claude Code version that wrote the log.
    pub claude_version: Option<String>,
    /// Timestamp of the first line.
    pub started: Option<String>,
    /// Timestamp of the last line.
    pub last: Option<String>,
    /// Number of turns (prompts) so far.
    pub turns: u32,
    /// The git branch the session started on.
    pub git_branch: Option<String>,
}
