//! A file's content at every change Claude made to it, rebuilt from the events (port
//! of the reference's `versions.py`). The adapter drops `originalFile` (it can be
//! megabytes), so the content before the first change comes from the raw log
//! ([`originals_from_log`]), or is "" for a created file. A change that does not fit
//! leaves the versions after it unknown (`None`), never wrong.

use std::collections::HashMap;
use std::io::BufRead;
use std::path::Path;

use serde_json::Value;

use super::diff::{Hunk, bash_files, hunks, line_counts};
use super::turns::normalize;
use crate::model::{Event, EventBody, ToolCall, ToolResult};

/// A hunk did not match the text it was applied to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchError(pub String);

/// One version of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// The turn of the change.
    pub turn: u32,
    /// The log line of the call.
    pub seq: u64,
    /// `create`, `edit`, `write` or `bash`.
    pub kind: &'static str,
    /// The content before, when known.
    pub before: Option<String>,
    /// The content after, when it could be rebuilt.
    pub after: Option<String>,
    /// Lines added.
    pub added: u64,
    /// Lines removed.
    pub removed: u64,
    /// Claude Code says the user changed the file after this edit.
    pub user_modified: bool,
}

fn split(text: &str) -> (Vec<String>, bool) {
    if text.is_empty() {
        return (Vec::new(), false);
    }
    let ends = text.ends_with('\n');
    let body = if ends { &text[..text.len() - 1] } else { text };
    (body.split('\n').map(str::to_string).collect(), ends)
}

/// Apply unified-diff hunks (old line numbers; " ", "-", "+" lines) to `text`.
pub fn apply_hunks(text: &str, hunks: &[Hunk]) -> Result<String, PatchError> {
    let (mut lines, ends) = split(text);
    let mut delta: i64 = 0;
    for h in hunks {
        let old: Vec<String> = h
            .lines
            .iter()
            .filter(|l| l.starts_with([' ', '-']))
            .map(|l| l[1..].to_string())
            .collect();
        let new: Vec<String> = h
            .lines
            .iter()
            .filter(|l| l.starts_with([' ', '+']))
            .map(|l| l[1..].to_string())
            .collect();
        let start = if old.is_empty() {
            h.old_start as i64
        } else {
            (h.old_start as i64 - 1).max(0)
        };
        let pos = (start + delta).max(0) as usize;
        if pos + old.len() > lines.len() || lines[pos..pos + old.len()] != old[..] {
            return Err(PatchError(format!(
                "hunk at line {} does not match",
                h.old_start
            )));
        }
        delta += new.len() as i64 - old.len() as i64;
        lines.splice(pos..pos + old.len(), new);
    }
    if lines.is_empty() {
        return Ok(String::new());
    }
    let tail = if ends || text.is_empty() { "\n" } else { "" };
    Ok(lines.join("\n") + tail)
}

fn edit(text: &str, old: &str, new: &str, replace_all: bool) -> Result<String, PatchError> {
    if !text.contains(old) {
        return Err(PatchError("old_string not found".into()));
    }
    Ok(if replace_all {
        text.replace(old, new)
    } else {
        text.replacen(old, new, 1)
    })
}

fn path_of(call: &ToolCall, result: &ToolResult) -> Option<String> {
    let p = call.input.get("file_path").and_then(Value::as_str);
    p.or_else(|| result.data.get("filePath").and_then(Value::as_str))
        .map(normalize)
}

fn bash_paths(result: &ToolResult) -> Vec<String> {
    let files = bash_files(Some(result)).unwrap_or_default();
    files
        .iter()
        .filter_map(|f| f.get("filePath").and_then(Value::as_str))
        .map(normalize)
        .collect()
}

/// (call, result) pairs that changed `path`, in log order (errors left out).
pub fn changes_of(events: &[Event], path: &str) -> Vec<(ToolCall, Event, ToolResult)> {
    let path = normalize(path);
    let mut calls: HashMap<String, (ToolCall, Event)> = HashMap::new();
    let mut out = Vec::new();
    for e in events {
        match &e.body {
            EventBody::ToolCall(c) => {
                calls.insert(c.id.clone(), (c.clone(), e.clone()));
            }
            EventBody::ToolResult(r) if !r.is_error => {
                let Some((c, ce)) = calls.remove(&r.tool_use_id) else {
                    continue;
                };
                let hit = match c.name.as_str() {
                    "Edit" | "MultiEdit" | "Write" => {
                        path_of(&c, r).as_deref() == Some(path.as_str())
                    }
                    "Bash" => bash_paths(r).contains(&path),
                    _ => false,
                };
                if hit {
                    out.push((c, ce, r.clone()));
                }
            }
            _ => {}
        }
    }
    out
}

fn str_in(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn next_text(
    call: &ToolCall,
    r: &ToolResult,
    text: Option<&str>,
    path: &str,
) -> (&'static str, Result<Option<String>, PatchError>) {
    let data = &r.data;
    match call.name.as_str() {
        "Write" => {
            let kind = if data.get("type").and_then(Value::as_str) == Some("create") {
                "create"
            } else {
                "write"
            };
            (kind, Ok(Some(str_in(&call.input, "content"))))
        }
        "Bash" => {
            let files = bash_files(Some(r)).unwrap_or_default();
            let mine = files.iter().filter(|f| {
                f.get("filePath")
                    .and_then(Value::as_str)
                    .map(normalize)
                    .as_deref()
                    == Some(path)
            });
            let hs: Vec<Hunk> = mine.flat_map(|f| hunks(f.get("hunks"))).collect();
            ("bash", text.map(|t| apply_hunks(t, &hs)).transpose())
        }
        _ => {
            let Some(text) = text else {
                return ("edit", Ok(None));
            };
            let patch = hunks(data.get("structuredPatch"));
            if !patch.is_empty() {
                return ("edit", apply_hunks(text, &patch).map(Some));
            }
            let edits = if call.name == "MultiEdit" {
                call.input
                    .get("edits")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            } else {
                vec![call.input.clone()]
            };
            let mut t = text.to_string();
            for ed in &edits {
                let all = ed
                    .get("replace_all")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                match edit(
                    &t,
                    &str_in(ed, "old_string"),
                    &str_in(ed, "new_string"),
                    all,
                ) {
                    Ok(next) => t = next,
                    Err(e) => return ("edit", Err(e)),
                }
            }
            ("edit", Ok(Some(t)))
        }
    }
}

/// Every version of `path` this session made, oldest first. `originals` maps a
/// result's `tool_use_id` to its `originalFile`.
pub fn versions(
    events: &[Event],
    path: &str,
    originals: &HashMap<String, Option<String>>,
) -> Vec<Version> {
    let path = normalize(path);
    let mut out = Vec::new();
    let mut text: Option<String> = None;
    for (i, (call, call_event, r)) in changes_of(events, &path).into_iter().enumerate() {
        if i == 0 {
            if r.data.get("type").and_then(Value::as_str) == Some("create") {
                text = Some(String::new());
            } else if let Some(original) = originals.get(&r.tool_use_id) {
                text = Some(original.clone().unwrap_or_default());
            }
        }
        let before = text.clone();
        let (kind, next) = next_text(&call, &r, text.as_deref(), &path);
        text = next.ok().flatten();
        let (added, removed) = match (&before, &text) {
            (Some(b), Some(a)) => line_counts(b, a),
            _ => (0, 0),
        };
        out.push(Version {
            turn: call_event.turn,
            seq: call_event.seq,
            kind,
            before,
            after: text.clone(),
            added,
            removed,
            user_modified: r
                .data
                .get("userModified")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    out
}

/// `tool_use_id` → `originalFile` for every result about `path`, read from the raw log.
pub fn originals_from_log(log: &Path, path: &str) -> HashMap<String, Option<String>> {
    let path = normalize(path);
    let base = path.rsplit('/').next().unwrap_or(&path).to_string();
    let needle = serde_json::to_string(&base).unwrap_or_default();
    let needle = needle.trim_matches('"').as_bytes().to_vec();
    let mut out = HashMap::new();
    scan_originals(
        log,
        &needle,
        |p| p == path,
        |id, original| {
            out.insert(id, original);
        },
    );
    out
}

/// For every file, the `originalFile` of its first change in the log, by `tool_use_id`:
/// all [`versions`] needs, read in one pass for every file (the review export read the
/// whole log once per changed file; review STA-16).
pub fn first_originals_from_log(log: &Path) -> HashMap<String, Option<String>> {
    let mut seen = std::collections::HashSet::new();
    let mut out = HashMap::new();
    scan_originals(
        log,
        b"",
        |p| seen.insert(p.to_string()),
        |id, original| {
            out.insert(id, original);
        },
    );
    out
}

/// Every log line with an `originalFile` (and `needle`) whose file `wanted` accepts:
/// `found(tool_use_id, originalFile)`.
fn scan_originals(
    log: &Path,
    needle: &[u8],
    mut wanted: impl FnMut(&str) -> bool,
    mut found: impl FnMut(String, Option<String>),
) {
    let Ok(file) = std::fs::File::open(log) else {
        return;
    };
    for raw in std::io::BufReader::new(file)
        .split(b'\n')
        .map_while(Result::ok)
    {
        let has = |n: &[u8]| n.is_empty() || raw.windows(n.len()).any(|w| w == n);
        if !has(b"originalFile") || !has(needle) {
            continue;
        }
        let Ok(d) = serde_json::from_slice::<Value>(&raw) else {
            continue;
        };
        let Some(r) = d.get("toolUseResult").filter(|r| r.is_object()) else {
            continue;
        };
        let Some(path) = r.get("filePath").and_then(Value::as_str).map(normalize) else {
            continue;
        };
        if !wanted(&path) {
            continue;
        }
        let blocks = d
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for b in blocks
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))
        {
            let original = r
                .get("originalFile")
                .and_then(Value::as_str)
                .map(str::to_string);
            found(str_in(b, "tool_use_id"), original);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(old_start: u64, lines: &[&str]) -> Hunk {
        Hunk {
            old_start,
            new_start: old_start,
            lines: lines.iter().map(|l| l.to_string()).collect(),
        }
    }

    #[test]
    fn a_hunk_that_does_not_fit_is_an_error() {
        assert!(apply_hunks("a\nb\n", &[hunk(1, &[" a", "-x", "+y"])]).is_err());
        assert_eq!(
            apply_hunks("", &[hunk(0, &["+a", "+b"])]).unwrap(),
            "a\nb\n"
        );
        assert_eq!(
            apply_hunks("1\n2\n3\n", &[hunk(2, &["-2", "+two", "+2b"])]).unwrap(),
            "1\ntwo\n2b\n3\n"
        );
    }
}
