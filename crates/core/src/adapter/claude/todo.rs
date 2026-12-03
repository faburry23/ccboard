//! The to-do list from both mechanisms (LOG_FORMAT §7): `TodoWrite` carries the whole
//! list; `TaskCreate`/`TaskUpdate` are incremental, keyed by the id from the create
//! result. Also the hook's carry-over text from the previous session.

use std::collections::HashMap;

use serde_json::Value;

use super::result::PendingCall;
use super::text::{opt_str, str_of, value_str};
use crate::model::{TodoItem, TodoSource, TodoUpdate};

/// The first words of the hook's carry-over text (step 1.10 writes it; the second is
/// what the previous version of this tool wrote, for imported archives).
const CARRIED_HEADS: [&str; 2] = [
    "Open to-dos carried over by ccboard",
    "Open to-dos carried over by ccview",
];

/// The task tools' list, rebuilt from creates and updates.
#[derive(Debug, Default)]
pub struct Tasks {
    items: HashMap<String, TodoItem>,
}

impl Tasks {
    /// The to-do list a successful result implies, if it implies one.
    pub fn update(
        &mut self,
        call: Option<&PendingCall>,
        output: &str,
        data: &serde_json::Map<String, Value>,
    ) -> Option<TodoUpdate> {
        let tool = call.map(|c| c.call.name.as_str());
        let input = call.map(|c| &c.call.input);
        if let Some(Value::Array(todos)) = data.get("newTodos") {
            return Some(todo_write(todos));
        }
        if let (Some("TodoWrite"), Some(input)) = (tool, input) {
            let todos = input
                .get("todos")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            return Some(todo_write(&todos));
        }
        match (tool, input) {
            (Some("TaskCreate"), Some(input)) => self.create(input, output, data)?,
            (Some("TaskUpdate"), Some(input)) => self.edit(input)?,
            _ => return None,
        }
        Some(self.list())
    }

    fn create(
        &mut self,
        input: &Value,
        output: &str,
        data: &serde_json::Map<String, Value>,
    ) -> Option<()> {
        let from_data = data
            .get("task")
            .and_then(|t| t.get("id"))
            .and_then(value_str);
        let id = from_data.or_else(|| created_id(output))?;
        let item = TodoItem {
            id: Some(id.clone()),
            subject: str_of(input, "subject").to_string(),
            status: "pending".into(),
            priority: priority(input.get("metadata")),
            active_form: opt_str(input, "activeForm"),
        };
        self.items.insert(id, item);
        Some(())
    }

    fn edit(&mut self, input: &Value) -> Option<()> {
        let id = input
            .get("taskId")
            .and_then(value_str)
            .filter(|s| !s.is_empty())?;
        let status = opt_str(input, "status");
        if status.as_deref() == Some("deleted") {
            self.items.remove(&id);
            return Some(());
        }
        let item = self.items.entry(id.clone()).or_insert_with(|| TodoItem {
            id: Some(id.clone()),
            subject: format!("Task #{id}"),
            status: "pending".into(),
            ..TodoItem::default()
        });
        if let Some(status) = status {
            item.status = status;
        }
        if let Some(subject) = input.get("subject") {
            item.subject = value_str(subject).unwrap_or_default();
        }
        if let Some(active) = input.get("activeForm") {
            item.active_form = active.as_str().map(str::to_string);
        }
        let meta = input.get("metadata");
        if meta.is_some_and(|m| m.get("priority").is_some()) {
            item.priority = priority(meta); // null removes it
        }
        Some(())
    }

    fn list(&self) -> TodoUpdate {
        let mut items: Vec<TodoItem> = self.items.values().cloned().collect();
        items.sort_by_key(|i| {
            let id = i.id.clone().unwrap_or_default();
            (id.len(), id)
        });
        TodoUpdate {
            items,
            source: TodoSource::Tasks,
            carried: false,
        }
    }
}

fn todo_write(todos: &[Value]) -> TodoUpdate {
    let items = todos
        .iter()
        .filter(|t| t.is_object())
        .map(|t| TodoItem {
            id: None,
            subject: t.get("content").and_then(value_str).unwrap_or_default(),
            status: t
                .get("status")
                .and_then(value_str)
                .unwrap_or_else(|| "pending".into()),
            priority: None,
            active_form: opt_str(t, "activeForm"),
        })
        .collect();
    TodoUpdate {
        items,
        source: TodoSource::TodoWrite,
        carried: false,
    }
}

/// The id in a "Task #N created" result.
fn created_id(output: &str) -> Option<String> {
    let rest = &output[output.find("Task #")? + "Task #".len()..];
    let id: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
    let after = rest[id.len()..].trim_start();
    (!id.is_empty() && after.starts_with("created")).then_some(id)
}

/// A task's `metadata.priority` as a whole number, when it is one.
fn priority(meta: Option<&Value>) -> Option<i64> {
    match meta?.get("priority")? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    }
}

/// True when a hook's output is the carry-over text.
pub fn is_carried(text: &str) -> bool {
    CARRIED_HEADS.iter().any(|head| text.contains(head))
}

/// The previous session's open to-dos from the carry-over text, shown until Claude
/// recreates them.
pub fn carried(text: &str) -> TodoUpdate {
    let items = text
        .lines()
        .filter_map(|line| carried_item(line.trim()))
        .collect();
    TodoUpdate {
        items,
        source: TodoSource::Tasks,
        carried: true,
    }
}

/// One `- [status] subject (priority N)` line.
fn carried_item(line: &str) -> Option<TodoItem> {
    let rest = line.strip_prefix("- [")?;
    let (status, rest) = rest.split_once("] ")?;
    if status.is_empty() || !status.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let suffix = rest
        .strip_suffix(')')
        .and_then(|r| r.rsplit_once(" (priority "));
    let (subject, priority) = match suffix {
        Some((subject, digits))
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            (subject, digits.parse().ok())
        }
        _ => (rest, None),
    };
    let status = if matches!(status, "pending" | "in_progress") {
        status
    } else {
        "pending"
    };
    Some(TodoItem {
        id: None,
        subject: subject.to_string(),
        status: status.to_string(),
        priority,
        active_form: None,
    })
}

/// The last to-do list in a whole log and the log's last time, without parsing every
/// line (review.md B.8: the hook must stay under 50 ms). Only the lines that can make a
/// list are fed to an adapter, in log order: the to-do tools' calls, the results for
/// those calls (found by their ids), whole lists (`newTodos`), carried-over text, and
/// the last line with a time (for the log's last time) and those after it. The task tools build the list from every create
/// and update, so reading only the tail would lose items.
pub fn last_in_log(bytes: &[u8]) -> (Option<TodoUpdate>, Option<String>) {
    use crate::adapter::Adapter;
    use regex::bytes::Regex;
    let marks = Regex::new(
        r#""(?:TodoWrite|TaskCreate|TaskUpdate)"|"newTodos"|Open to-dos carried over by"#,
    )
    .expect("a valid pattern");
    let mut starts: Vec<usize> = marks
        .find_iter(bytes)
        .map(|m| line_at(bytes, m.start()).0)
        .collect();
    starts.dedup();
    let ids: Vec<String> = starts
        .iter()
        .filter_map(|&at| serde_json::from_slice::<Value>(line(bytes, at)).ok())
        .flat_map(|v| todo_call_ids(&v))
        .collect();
    if !ids.is_empty() {
        let quoted: Vec<String> = ids
            .iter()
            .map(|id| regex::escape(&format!("\"{id}\"")))
            .collect();
        if let Ok(results) = Regex::new(&quoted.join("|")) {
            starts.extend(
                results
                    .find_iter(bytes)
                    .map(|m| line_at(bytes, m.start()).0),
            );
        }
    }
    // the last line with a time, and any after it, for the log's last time
    let time = Regex::new(r#""timestamp"\s*:"#).expect("a valid pattern");
    let mut end = bytes.len();
    while end > 0 {
        let at = line_at(bytes, end - 1).0;
        starts.push(at);
        // a nested "timestamp" (a file-history-snapshot's `snapshot.timestamp`) is no
        // line time: only a top-level one is (review ADP-3)
        let candidate = line(bytes, at);
        let top_level = || {
            serde_json::from_slice::<Value>(candidate).is_ok_and(|v| {
                v.get("timestamp")
                    .and_then(Value::as_str)
                    .is_some_and(|t| !t.is_empty())
            })
        };
        if time.is_match(candidate) && top_level() {
            break;
        }
        end = at;
    }
    starts.sort_unstable();
    starts.dedup();
    let mut adapter = super::ClaudeAdapter::new();
    let mut last = None;
    for at in starts {
        for e in adapter.feed(line(bytes, at)) {
            if let crate::model::EventBody::TodoUpdate(u) = e.body {
                last = Some(u);
            }
        }
    }
    (last, adapter.meta().last.clone())
}

/// The start of the line holding byte `at`, and the index of its newline (or the end).
fn line_at(bytes: &[u8], at: usize) -> (usize, usize) {
    let start = bytes[..at]
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |i| i + 1);
    let end = bytes[at..]
        .iter()
        .position(|b| *b == b'\n')
        .map_or(bytes.len(), |i| at + i);
    (start, end)
}

/// The line starting at `at`, newline included.
fn line(bytes: &[u8], at: usize) -> &[u8] {
    let end = line_at(bytes, at).1;
    &bytes[at..(end + 1).min(bytes.len())]
}

/// The ids of the to-do tools' calls in one log line.
fn todo_call_ids(v: &Value) -> Vec<String> {
    let content = v.pointer("/message/content").and_then(Value::as_array);
    content
        .into_iter()
        .flatten()
        .filter(|c| c.get("type").and_then(Value::as_str) == Some("tool_use"))
        .filter(|c| {
            matches!(
                c.get("name").and_then(Value::as_str),
                Some("TodoWrite" | "TaskCreate" | "TaskUpdate")
            )
        })
        .filter_map(|c| c.get("id").and_then(Value::as_str).map(str::to_string))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn created_ids() {
        assert_eq!(
            created_id("Task #12 created successfully").as_deref(),
            Some("12")
        );
        assert_eq!(created_id("Task #12 updated"), None);
    }

    #[test]
    fn carried_lines() {
        let item = carried_item("- [pending] Run 'echo two' (priority 1)").unwrap();
        assert_eq!(
            (item.subject.as_str(), item.priority),
            ("Run 'echo two'", Some(1))
        );
        let item = carried_item("- [done] Run 'echo (three)'").unwrap();
        assert_eq!(
            (item.subject.as_str(), item.status.as_str()),
            ("Run 'echo (three)'", "pending")
        );
        assert!(carried_item("Recreate them with TaskCreate").is_none());
    }
}
