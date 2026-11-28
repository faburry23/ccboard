//! One-line descriptions of tool calls, e.g. `$ uv run pytest -q` or `Read …/src/app.py`.

use serde_json::Value;

use super::text::{clip, str_of};

/// The longest summary, in characters.
const MAX_SUMMARY: usize = 120;

/// A path shortened to its last `keep` parts, keeping the separator it was given.
pub fn short_path(path: &str, keep: usize) -> String {
    let sep = if path.contains('\\') && !path.contains('/') {
        '\\'
    } else {
        '/'
    };
    let parts: Vec<&str> = path.trim_end_matches(sep).split(sep).collect();
    if parts.len() <= keep + 1 {
        return path.to_string();
    }
    let tail = parts[parts.len() - keep..].join(&sep.to_string());
    format!("…{sep}{tail}")
}

/// The one-line summary of a call: `$ <first line>` for Bash, else `<label> <detail>`.
pub fn call_summary(tool: &str, input: &Value) -> String {
    let what = if tool == "Bash" {
        let command = str_of(input, "command").trim();
        format!("$ {}", command.lines().next().unwrap_or(""))
    } else {
        let (label, detail) = tool_summary(tool, input);
        let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
        format!("{label} {detail}").trim().to_string()
    };
    clip(&what, MAX_SUMMARY)
}

/// (label, detail) for a one-line entry, e.g. ("Read", "…/src/app.py").
pub fn tool_summary(tool: &str, input: &Value) -> (String, String) {
    let g = |key: &str| value_text(input.get(key));
    if let Some(rest) = tool.strip_prefix("mcp__") {
        let (server, name) = rest.split_once("__").unwrap_or((rest, ""));
        return (format!("{server} · {name}"), first_scalar(input, true));
    }
    let detail = match tool {
        "Read" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => file_detail(tool, input),
        "Grep" => grep_detail(input),
        "Glob" => g("pattern"),
        "WebFetch" => g("url"),
        "WebSearch" | "ToolSearch" => g("query"),
        "Agent" | "Task" => or_else(g("description"), g("subagent_type")),
        "TodoWrite" => format!("{} items", array_len(input.get("todos"))),
        "TaskCreate" => g("subject"),
        "TaskUpdate" => format!("#{} → {}", g("taskId"), or_else(g("status"), "edit".into())),
        "Skill" => or_else(g("skill"), g("command")),
        _ => first_scalar(input, false),
    };
    (tool.to_string(), detail)
}

fn file_detail(tool: &str, input: &Value) -> String {
    let path = or_else(
        value_text(input.get("file_path")),
        value_text(input.get("notebook_path")),
    );
    let mut detail = short_path(&path, 3);
    let (offset, limit) = (input.get("offset"), input.get("limit"));
    if tool == "Read" && (is_set(offset) || is_set(limit)) {
        let start = if is_set(offset) {
            value_text(offset)
        } else {
            "1".into()
        };
        detail += &format!(" [{start}:+{}]", value_text(limit));
    }
    detail
}

fn grep_detail(input: &Value) -> String {
    let pattern = format!("'{}'", value_text(input.get("pattern")));
    match input.get("path") {
        Some(p) if is_set(Some(p)) => {
            format!("{pattern} in {}", short_path(&value_text(Some(p)), 3))
        }
        _ => pattern,
    }
}

/// The first string value of the input (or the first number too, when `numbers`).
fn first_scalar(input: &Value, numbers: bool) -> String {
    let Some(map) = input.as_object() else {
        return String::new();
    };
    map.values()
        .find(|v| v.is_string() || (numbers && v.is_number()))
        .map(|v| value_text(Some(v)))
        .unwrap_or_default()
}

/// A value as display text: strings as they are, numbers and booleans written out,
/// missing, null, false-y and empty values as "".
fn value_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) if n.as_f64() != Some(0.0) => n.to_string(),
        Some(Value::Bool(true)) => "True".into(),
        _ => String::new(),
    }
}

fn is_set(value: Option<&Value>) -> bool {
    !value_text(value).is_empty()
}

fn or_else(first: String, second: String) -> String {
    if first.is_empty() { second } else { first }
}

fn array_len(value: Option<&Value>) -> usize {
    value.and_then(Value::as_array).map_or(0, Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn short_path_keeps_the_separator_it_was_given() {
        assert_eq!(short_path("/a/b/c/d/e.py", 3), "…/c/d/e.py");
        assert_eq!(
            short_path("C:\\Users\\x\\proj\\src\\e.py", 3),
            "…\\proj\\src\\e.py"
        );
        assert_eq!(short_path("src/e.py", 3), "src/e.py");
    }

    #[test]
    fn bash_is_the_first_command_line() {
        let input = json!({"command": "  uv run pytest -q\necho done", "description": "x"});
        assert_eq!(call_summary("Bash", &input), "$ uv run pytest -q");
    }

    #[test]
    fn files_and_searches() {
        let read =
            json!({"file_path": "/Users/dev/demo/src/app/main.py", "offset": 10, "limit": 5});
        assert_eq!(
            call_summary("Read", &read),
            "Read …/src/app/main.py [10:+5]"
        );
        let grep = json!({"pattern": "TODO", "path": "/a/b/c/d"});
        assert_eq!(call_summary("Grep", &grep), "Grep 'TODO' in …/b/c/d");
        assert_eq!(
            call_summary("WebSearch", &json!({"query": "tauri"})),
            "WebSearch tauri"
        );
    }

    #[test]
    fn mcp_tools_name_their_server() {
        let input = json!({"limit": 3, "q": "x"});
        assert_eq!(
            call_summary("mcp__github__search_issues", &input),
            "github · search_issues 3"
        );
    }

    #[test]
    fn tasks_and_todos() {
        let update = json!({"taskId": "2", "status": "completed"});
        assert_eq!(
            call_summary("TaskUpdate", &update),
            "TaskUpdate #2 → completed"
        );
        assert_eq!(
            call_summary("TaskUpdate", &json!({"taskId": "2"})),
            "TaskUpdate #2 → edit"
        );
        let todos = json!({"todos": [{}, {}]});
        assert_eq!(call_summary("TodoWrite", &todos), "TodoWrite 2 items");
    }

    #[test]
    fn long_summaries_are_clipped() {
        let input = json!({"command": "x".repeat(500)});
        assert_eq!(call_summary("Bash", &input).chars().count(), 120);
    }
}
