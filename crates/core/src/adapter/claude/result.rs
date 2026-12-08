//! Tool results: paired to their call by `tool_use_id` (LOG_FORMAT §5–6).

use serde_json::{Map, Value};

use super::text::{clip, count_images, str_of, text_of, truthy};
use super::time::duration_ms;
use super::{ClaudeAdapter, Envelope, background};
use crate::model::{ErrorKind, Event, EventBody, Notice, ToolCall, ToolResult};

/// The keys of `toolUseResult` the board reads. The rest (original files, old and new
/// strings, file bodies) can be megabytes and is dropped.
pub const DATA_KEYS: [&str; 28] = [
    "stdout",
    "stderr",
    "interrupted",
    "returnCodeInterpretation",
    "backgroundTaskId",
    "timedOutAfterMs",
    "persistedOutputPath",
    "persistedOutputSize",
    "bashEditDiff",
    "structuredPatch",
    "userModified", // the user changed the file after Claude's edit
    "type",
    "filePath",
    "taskId",
    "task",
    "newTodos",
    "success",
    "answers", // AskUserQuestion: {question: answer}
    "statusChange",
    "url",
    "code",
    "codeText",
    "bytes",
    "durationMs",
    "query",
    "results",
    "durationSeconds",
    "isAsync", // an Agent launched in the background (owner's note 4)
];

/// Where a `toolUseResult` that is not an object (a string or a list) is kept in `data`.
pub const RAW_DATA_KEY: &str = "value";

impl ClaudeAdapter {
    /// One `tool_result` block of a user line.
    pub(super) fn result(&mut self, b: &Value, d: &Value) -> Vec<Event> {
        let mut env = self.envelope(d);
        let id = str_of(b, "tool_use_id").to_string();
        let is_error = truthy(b, "is_error");
        let output = text_of(b.get("content"));
        if self.answered.contains(&id) {
            return self.second_result(&env, is_error, &output);
        }
        let call = self.calls.remove(&id);
        if call.is_none() {
            self.skipped.add("orphan-result");
        }
        if !id.is_empty() {
            self.answered.insert(&id, ());
        }
        if let Some(call) = &call {
            env.sidechain |= call.sidechain;
        }
        let result = build_result(&env, b, d, call.as_ref(), id, is_error, output);
        let mut out = vec![env.event(EventBody::ToolResult(result))];
        out.extend(self.after_result(&env, call.as_ref(), &out[0]));
        out
    }

    /// A second result for an answered call: an interruption logged after the real
    /// result (LOG_FORMAT §5). Never a second ToolResult.
    fn second_result(&mut self, env: &Envelope, is_error: bool, output: &str) -> Vec<Event> {
        if is_error || output.to_lowercase().contains("interrupt") {
            let text = output.trim().trim_matches(|c| c == '[' || c == ']');
            return vec![env.event(EventBody::Notice(Notice {
                kind: "interrupted".into(),
                text: clip(text, 200),
            }))];
        }
        self.skipped.add("second-result");
        Vec::new()
    }

    /// Events a successful result implies: a to-do list, a background task.
    fn after_result(
        &mut self,
        env: &Envelope,
        call: Option<&PendingCall>,
        result: &Event,
    ) -> Vec<Event> {
        let EventBody::ToolResult(r) = &result.body else {
            return Vec::new();
        };
        if r.is_error {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some(update) = self.tasks.update(call, &r.content, &r.data) {
            out.push(env.event(EventBody::TodoUpdate(update)));
        }
        let ts = env.ts.as_deref();
        if let Some(body) = background::from_result(call, &r.content, &r.data, ts) {
            out.push(env.event(body));
        }
        out
    }
}

/// A call waiting for its result.
#[derive(Debug, Clone)]
pub struct PendingCall {
    /// The call as emitted.
    pub call: ToolCall,
    /// Its log timestamp, for the duration.
    pub ts: Option<String>,
    /// It came from a subagent.
    pub sidechain: bool,
}

fn build_result(
    env: &Envelope,
    b: &Value,
    d: &Value,
    call: Option<&PendingCall>,
    tool_use_id: String,
    is_error: bool,
    output: String,
) -> ToolResult {
    let data = trimmed_data(d.get("toolUseResult"));
    let (exit_code, mut content) = split_exit_code(&output);
    let note = data
        .get("returnCodeInterpretation")
        .and_then(Value::as_str)
        .map(str::to_string);
    let spilled = data
        .get("persistedOutputPath")
        .and_then(Value::as_str)
        .map(str::to_string);
    // Keep just the preview; the path is kept separately.
    if spilled.is_some()
        && let Some(preview) = persisted_preview(&content)
    {
        content = preview;
    }
    let exit_code = exit_code
        .or_else(|| (!is_error && note.is_none() && data.contains_key("stdout")).then_some(0));
    ToolResult {
        tool_use_id,
        error_kind: error_kind(is_error, &output),
        is_error,
        benign_nonzero: note,
        duration_ms: call.and_then(|c| duration_ms(c.ts.as_deref(), env.ts.as_deref())),
        spilled_path: spilled.map(Into::into),
        tool: call.map(|c| c.call.name.clone()),
        exit_code,
        interrupted: data
            .get("interrupted")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        images: count_images(b.get("content")),
        content,
        data,
    }
}

/// The `DATA_KEYS` subset of an object; a string or list is kept whole under
/// [`RAW_DATA_KEY`].
fn trimmed_data(raw: Option<&Value>) -> Map<String, Value> {
    match raw {
        Some(Value::Object(map)) => map
            .iter()
            .filter(|(k, _)| DATA_KEYS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        Some(v @ (Value::String(_) | Value::Array(_))) => {
            Map::from_iter([(RAW_DATA_KEY.to_string(), v.clone())])
        }
        _ => Map::new(),
    }
}

/// The exit code of an `Exit code N` (or `Error: Exit code N`) prefix, and the text
/// without it.
fn split_exit_code(output: &str) -> (Option<i32>, String) {
    let rest = output.strip_prefix("Error: ").unwrap_or(output);
    let Some(rest) = rest.strip_prefix("Exit code ") else {
        return (None, output.to_string());
    };
    let sign = usize::from(rest.starts_with('-'));
    let digits = rest[sign..].bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return (None, output.to_string());
    }
    let code = rest[..sign + digits].parse().ok();
    let tail = &rest[sign + digits..];
    (code, tail.strip_prefix('\n').unwrap_or(tail).to_string())
}

/// The preview inside `<persisted-output>…Preview…:\n<preview>\n</persisted-output>`.
fn persisted_preview(text: &str) -> Option<String> {
    const OPEN: &str = "<persisted-output>";
    const CLOSE: &str = "</persisted-output>";
    let start = text.find(OPEN)? + OPEN.len();
    let mut from = start;
    while let Some(at) = text[from..].find("Preview") {
        let line_start = from + at;
        let line_end = text[line_start..].find('\n').map(|n| line_start + n)?;
        if text[..line_end].ends_with(':') {
            let body = &text[line_end + 1..];
            let end = body.find(CLOSE)?;
            let preview = &body[..end];
            return Some(preview.strip_suffix('\n').unwrap_or(preview).to_string());
        }
        from = line_end;
    }
    None
}

/// Why a result is an error, told apart by its text (LOG_FORMAT §5).
fn error_kind(is_error: bool, output: &str) -> ErrorKind {
    if !is_error {
        return ErrorKind::None;
    }
    let low = output.to_lowercase();
    if split_exit_code(output).0.is_some() {
        ErrorKind::ExitCode
    } else if low.contains("doesn't want to proceed")
        || low.contains("permission for this action was denied")
    {
        ErrorKind::Denied
    } else if output.trim_start().starts_with("<tool_use_error>") {
        ErrorKind::BadCall
    } else {
        ErrorKind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_prefix() {
        assert_eq!(
            split_exit_code("Exit code 2\npython: no"),
            (Some(2), "python: no".into())
        );
        assert_eq!(
            split_exit_code("Error: Exit code -1\n"),
            (Some(-1), "".into())
        );
        assert_eq!(split_exit_code("Exit code x"), (None, "Exit code x".into()));
    }

    #[test]
    fn persisted_preview_is_the_inner_text() {
        let text = "<persisted-output>\nOutput too large. Full output saved to: /x\n\nPreview (first 2KB):\nline 1\n</persisted-output>";
        assert_eq!(persisted_preview(text).as_deref(), Some("line 1"));
        assert_eq!(persisted_preview("no wrapper"), None);
    }

    #[test]
    fn error_kinds() {
        assert_eq!(error_kind(false, "Exit code 1"), ErrorKind::None);
        assert_eq!(error_kind(true, "Exit code 1\nboom"), ErrorKind::ExitCode);
        assert_eq!(
            error_kind(true, "The user doesn't want to proceed with this tool use."),
            ErrorKind::Denied
        );
        assert_eq!(
            error_kind(
                true,
                "Permission for this action was denied by the classifier"
            ),
            ErrorKind::Denied
        );
        assert_eq!(
            error_kind(
                true,
                "<tool_use_error>File has not been read yet</tool_use_error>"
            ),
            ErrorKind::BadCall
        );
        assert_eq!(error_kind(true, "fetch failed"), ErrorKind::Other);
    }
}
