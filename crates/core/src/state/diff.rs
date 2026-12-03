//! File diffs from tool calls and results (port of the reference's `diffs.py`).
//!
//! Sources, best first: the result's `structuredPatch` (Claude Code's own hunks); a
//! Bash result's `bashEditDiff`; before a result arrives, or without a patch, a diff of
//! the call's input with line numbers relative to the snippet (`approximate`).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::{ToolCall, ToolResult};

/// The most a line diff may take before it settles for a correct but larger diff.
pub const DIFF_DEADLINE: std::time::Duration = std::time::Duration::from_millis(200);

/// Tools whose calls change one file.
pub const EDIT_TOOLS: [&str; 3] = ["Edit", "MultiEdit", "Write"];

/// One hunk of a unified diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunk {
    /// First line in the old file.
    pub old_start: u64,
    /// First line in the new file.
    pub new_start: u64,
    /// The lines, each starting with " ", "-", "+" or "\\".
    pub lines: Vec<String>,
}

/// What kind of change made a diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    /// An edit of part of a file.
    Edit,
    /// A new file.
    Create,
    /// A Write over an existing file, with its patch.
    Overwrite,
    /// A Write whose result is not known yet.
    Write,
    /// A file a Bash command changed.
    Bash,
}

/// The change to one file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileDiff {
    /// The file.
    pub path: String,
    /// What made the change.
    pub kind: DiffKind,
    /// The hunks.
    pub hunks: Vec<Hunk>,
    /// The whole new file, for a create or a pending write.
    pub content: Option<String>,
    /// Line numbers are relative to the snippet.
    pub approximate: bool,
}

impl FileDiff {
    fn new(path: &str, kind: DiffKind, hunks: Vec<Hunk>) -> Self {
        Self {
            path: path.to_string(),
            kind,
            hunks,
            content: None,
            approximate: false,
        }
    }

    /// Lines added.
    pub fn added(&self) -> u64 {
        if let (Some(content), true) = (&self.content, self.hunks.is_empty()) {
            return content.lines().count() as u64;
        }
        self.count('+')
    }

    /// Lines removed.
    pub fn removed(&self) -> u64 {
        self.count('-')
    }

    fn count(&self, mark: char) -> u64 {
        let lines = self.hunks.iter().flat_map(|h| &h.lines);
        lines.filter(|l| l.starts_with(mark)).count() as u64
    }
}

fn data(result: Option<&ToolResult>) -> Option<&Map<String, Value>> {
    result.map(|r| &r.data)
}

/// True when the call changes files.
pub fn is_file_change(call: &ToolCall, result: Option<&ToolResult>) -> bool {
    EDIT_TOOLS.contains(&call.name.as_str())
        || (call.name == "Bash" && bash_files(result).is_some())
}

/// The diffs of one call (and its result, once it arrived).
pub fn diffs_for(call: &ToolCall, result: Option<&ToolResult>) -> Vec<FileDiff> {
    let empty = Map::new();
    let data = data(result).unwrap_or(&empty);
    let input = &call.input;
    let path = first_str(&[input.get("file_path"), data.get("filePath")]);
    if call.name == "Bash" {
        let files = bash_files(result).unwrap_or_default();
        let files = files.iter().filter(|f| f.is_object());
        return files
            .map(|f| {
                FileDiff::new(
                    &str_or(f.get("filePath"), "?"),
                    DiffKind::Bash,
                    hunks(f.get("hunks")),
                )
            })
            .collect();
    }
    let patch = hunks(data.get("structuredPatch"));
    if call.name == "Write" {
        return vec![write_diff(&path, data, input, patch)];
    }
    if !patch.is_empty() {
        return vec![FileDiff::new(&path, DiffKind::Edit, patch)];
    }
    let hunks = if call.name == "MultiEdit" {
        let edits = input
            .get("edits")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        edits
            .iter()
            .filter(|e| e.is_object())
            .flat_map(snippet_diff)
            .collect()
    } else {
        snippet_diff(input)
    };
    let mut diff = FileDiff::new(&path, DiffKind::Edit, hunks);
    diff.approximate = true;
    vec![diff]
}

fn write_diff(path: &str, data: &Map<String, Value>, input: &Value, patch: Vec<Hunk>) -> FileDiff {
    let kind = data.get("type").and_then(Value::as_str);
    if kind == Some("update") && !patch.is_empty() {
        return FileDiff::new(path, DiffKind::Overwrite, patch);
    }
    let content = data
        .get("content")
        .and_then(Value::as_str)
        .or_else(|| input.get("content").and_then(Value::as_str));
    let kind = if kind == Some("create") {
        DiffKind::Create
    } else {
        DiffKind::Write
    };
    let mut diff = FileDiff::new(path, kind, Vec::new());
    diff.content = Some(content.unwrap_or("").to_string());
    diff
}

/// Files a Bash command changed beyond those listed (Claude Code caps the list).
pub fn more_files(result: Option<&ToolResult>) -> u64 {
    let bed = data(result).and_then(|d| d.get("bashEditDiff"));
    bed.and_then(|b| b.get("moreFiles"))
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

/// The `bashEditDiff.files` list of a Bash result, when it has entries.
pub fn bash_files(result: Option<&ToolResult>) -> Option<Vec<Value>> {
    let bed = data(result)?.get("bashEditDiff")?;
    let files = bed.get("files")?.as_array()?;
    (!files.is_empty()).then(|| files.clone())
}

/// Hunks in Claude Code's `structuredPatch` shape.
pub fn hunks(raw: Option<&Value>) -> Vec<Hunk> {
    let Some(Value::Array(list)) = raw else {
        return Vec::new();
    };
    let hunk = |h: &Value| {
        let lines = h.get("lines")?.as_array()?;
        Some(Hunk {
            old_start: h.get("oldStart").and_then(Value::as_u64).unwrap_or(0),
            new_start: h.get("newStart").and_then(Value::as_u64).unwrap_or(0),
            lines: lines.iter().map(display).collect(),
        })
    };
    list.iter().filter_map(hunk).collect()
}

/// A unified diff (3 lines of context) of `old_string` to `new_string`.
pub fn snippet_diff(input: &Value) -> Vec<Hunk> {
    let old = str_or(input.get("old_string"), "");
    let new = str_or(input.get("new_string"), "");
    line_diff(&old, &new)
}

/// A unified diff of two texts, line by line, with difflib's hunk numbering.
pub fn line_diff(old: &str, new: &str) -> Vec<Hunk> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    // Myers takes O((N+M)·D): two 10k-line snippets that share nothing took seconds,
    // in the follower; past the deadline the diff is correct but not minimal (review
    // STA-16)
    let diff = similar::TextDiff::configure()
        .timeout(DIFF_DEADLINE)
        .diff_slices(&old, &new);
    let mut out = Vec::new();
    for group in diff.grouped_ops(3) {
        let (Some(first), Some(last)) = (group.first(), group.last()) else {
            continue;
        };
        let old_range = first.old_range().start..last.old_range().end;
        let new_range = first.new_range().start..last.new_range().end;
        let start = |r: &std::ops::Range<usize>| {
            if r.is_empty() {
                r.start as u64
            } else {
                r.start as u64 + 1
            }
        };
        let mut lines = Vec::new();
        for op in &group {
            for change in diff.iter_changes(op) {
                let mark = match change.tag() {
                    similar::ChangeTag::Equal => ' ',
                    similar::ChangeTag::Delete => '-',
                    similar::ChangeTag::Insert => '+',
                };
                lines.push(format!("{mark}{}", change.value()));
            }
        }
        out.push(Hunk {
            old_start: start(&old_range),
            new_start: start(&new_range),
            lines,
        });
    }
    out
}

/// Lines added and removed between two texts.
pub fn line_counts(old: &str, new: &str) -> (u64, u64) {
    let hunks = line_diff(old, new);
    let lines = hunks.iter().flat_map(|h| &h.lines);
    lines.fold((0, 0), |(a, r), l| match l.chars().next() {
        Some('+') => (a + 1, r),
        Some('-') => (a, r + 1),
        _ => (a, r),
    })
}

fn display(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn str_or(value: Option<&Value>, default: &str) -> String {
    match value {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(v @ (Value::Number(_) | Value::Bool(true))) => v.to_string(),
        _ => default.to_string(),
    }
}

fn first_str(values: &[Option<&Value>]) -> String {
    values
        .iter()
        .map(|v| str_or(*v, ""))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn snippet_diff_keeps_removed_markdown_rule() {
        let hunks = snippet_diff(&json!({"old_string": "a\n---\nb", "new_string": "a\nb"}));
        assert_eq!(hunks[0].lines, [" a", "----", " b"]);
        assert_eq!((hunks[0].old_start, hunks[0].new_start), (1, 1));
    }

    #[test]
    fn insertion_into_an_empty_text_numbers_like_difflib() {
        let hunks = line_diff("", "a\nb");
        assert_eq!((hunks[0].old_start, hunks[0].new_start), (0, 1));
        assert_eq!(line_counts("x\ny\n", "x\nY\nz\n"), (2, 1));
    }
}
