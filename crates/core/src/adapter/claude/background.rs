//! Background tasks: Bash commands run or moved to the background, monitors, subagents
//! launched in the background, and the notifications about them.

use serde_json::{Map, Value};

use super::result::PendingCall;
use super::text::{flag, str_of, tag, truthy, value_str};
use crate::model::{BackgroundEvent, BackgroundKind, BackgroundStart, EventBody};

/// A background task starting (Bash in the background, a Monitor, a background Agent) or
/// being stopped, implied by a successful result.
pub fn from_result(
    call: Option<&PendingCall>,
    output: &str,
    data: &Map<String, Value>,
    result_ts: Option<&str>,
) -> Option<EventBody> {
    if let Some(task_id) = data
        .get("backgroundTaskId")
        .and_then(value_str)
        .filter(|s| !s.is_empty())
    {
        return Some(bash_start(call, output, data, task_id, result_ts));
    }
    let call = call?;
    let input = &call.call.input;
    match call.call.name.as_str() {
        "Monitor" => {
            let task_id = data
                .get("taskId")
                .and_then(value_str)
                .filter(|s| !s.is_empty())?;
            let label = first_set(str_of(input, "description"), str_of(input, "command"));
            Some(EventBody::BackgroundStart(BackgroundStart {
                task_id,
                tool_use_id: call.call.id.clone(),
                kind: BackgroundKind::Monitor,
                label: label.to_string(),
                command: str_of(input, "command").to_string(),
                output_path: None,
                moved: false,
                started: call.ts.clone(),
            }))
        }
        // a launched background agent: its task is known by the call's id, which its
        // <task-notification> names as <tool-use-id> (review LEAD-1). Known by its result,
        // since newer Claude Code launches in the background without the input flag
        // (owner's note 4): `toolUseResult.isAsync` (seen 2026-12-08), else the launch text;
        // the flag stays one more sign.
        "Agent" | "Task"
            if flag(input, "run_in_background")
                || data.get("isAsync").and_then(Value::as_bool) == Some(true)
                || agent_launched(output) =>
        {
            let label = first_set(str_of(input, "description"), str_of(input, "subagent_type"));
            Some(EventBody::BackgroundStart(BackgroundStart {
                task_id: call.call.id.clone(),
                tool_use_id: call.call.id.clone(),
                kind: BackgroundKind::Agent,
                label: label.to_string(),
                command: String::new(),
                output_path: None,
                moved: false,
                started: call.ts.clone(),
            }))
        }
        "TaskStop" => {
            let task_id = input
                .get("task_id")
                .and_then(value_str)
                .filter(|s| !s.is_empty())?;
            Some(EventBody::BackgroundEvent(BackgroundEvent {
                task_id,
                status: Some("stopped".into()),
                text: "stopped by Claude".into(),
                ..BackgroundEvent::default()
            }))
        }
        _ => None,
    }
}

/// The text Claude Code answers a background agent's launch with ("Async agent launched
/// successfully…"): the one sign known to be in every such result (LOG_FORMAT, "Background
/// agents"). A foreground agent's result is its report.
const AGENT_LAUNCHED: &str = "Async agent launched";

fn agent_launched(output: &str) -> bool {
    output.trim_start().starts_with(AGENT_LAUNCHED)
}

fn bash_start(
    call: Option<&PendingCall>,
    output: &str,
    data: &Map<String, Value>,
    task_id: String,
    result_ts: Option<&str>,
) -> EventBody {
    let input = call.map(|c| c.call.input.clone()).unwrap_or(Value::Null);
    let command = str_of(&input, "command").to_string();
    let first_line = command.trim().lines().next().unwrap_or("");
    EventBody::BackgroundStart(BackgroundStart {
        task_id,
        tool_use_id: call.map(|c| c.call.id.clone()).unwrap_or_default(),
        kind: BackgroundKind::Bash,
        label: first_set(str_of(&input, "description"), first_line).to_string(),
        output_path: output_file(output).map(Into::into),
        moved: truthy(&Value::Object(data.clone()), "timedOutAfterMs"),
        started: match call {
            Some(c) => c.ts.clone(),
            None => result_ts.map(str::to_string),
        },
        command,
    })
}

/// The path in "Output is being written to: <path>.output".
fn output_file(output: &str) -> Option<String> {
    const MARK: &str = "Output is being written to: ";
    let rest = &output[output.find(MARK)? + MARK.len()..];
    let word: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
    let end = word.find(".output")? + ".output".len();
    Some(word[..end].to_string())
}

/// The background event in a `<task-notification>`, when it names a task (by
/// `<task-id>`, or by `<tool-use-id>` alone).
pub fn from_notification(text: &str, summary: &str) -> Option<BackgroundEvent> {
    let tool_use_id = tag(text, "tool-use-id").filter(|s| !s.is_empty());
    let task_id = tag(text, "task-id")
        .filter(|s| !s.is_empty())
        .or_else(|| tool_use_id.clone())?;
    Some(BackgroundEvent {
        task_id,
        tool_use_id,
        status: tag(text, "status").filter(|s| !s.is_empty()),
        text: summary.to_string(),
        event: tag(text, "event").unwrap_or_default(),
        exit_code: exit_code_in(summary),
        output_path: tag(text, "output-file")
            .filter(|s| !s.is_empty())
            .map(Into::into),
    })
}

/// N in "... (exit code N)": the first "exit code " followed by a number, as the
/// reference's `exit code (-?\d+)` search (review ADP-4).
fn exit_code_in(summary: &str) -> Option<i32> {
    const MARK: &str = "exit code ";
    summary.match_indices(MARK).find_map(|(at, _)| {
        let rest = &summary[at + MARK.len()..];
        let sign = usize::from(rest.starts_with('-'));
        let digits = rest[sign..].bytes().take_while(u8::is_ascii_digit).count();
        rest[..sign + digits].parse().ok()
    })
}

fn first_set<'a>(first: &'a str, second: &'a str) -> &'a str {
    if first.is_empty() { second } else { first }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_files_and_exit_codes() {
        let text = "Command running in background with ID: bg1. Output is being written to: /tmp/bg1.output. You will";
        assert_eq!(output_file(text).as_deref(), Some("/tmp/bg1.output"));
        assert_eq!(exit_code_in("failed (exit code 1)"), Some(1));
        assert_eq!(exit_code_in("completed"), None);
        // review ADP-4: the command's own text may say "exit code " first (the finding's
        // example, `grep 'exit code' x.log`, has a quote after "code" and never matched)
        assert_eq!(
            exit_code_in("Background command \"grep 'exit code ' x.log\" failed (exit code 1)"),
            Some(1)
        );
        assert_eq!(exit_code_in("echo exit code -x (exit code -2)"), Some(-2));
    }
}
