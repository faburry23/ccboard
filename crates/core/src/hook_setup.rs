//! The hook's registration in Claude Code's `settings.json` (PLAN 9.6a): pure functions on
//! JSON values, no file I/O. `ccboard init` and the desktop app's Help menu both use them,
//! and each writes the file itself (atomically, after asking).

use std::path::Path;

use serde_json::{Value, json};

/// The Claude Code events the hook is registered for.
pub const EVENTS: [&str; 4] = ["SessionStart", "Notification", "Stop", "SessionEnd"];

/// One of our hooks as registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    /// The program the hook runs: its path, unquoted.
    pub command: String,
    /// SessionStart also runs `--carry-over` (the open to-dos into a new session).
    pub carry_over: bool,
    /// The [`EVENTS`] with none of ours (an install from before one was added): Update
    /// hook… adds them.
    pub missing: Vec<String>,
}

/// Characters a shell reads in a word (`$`, quotes, a backtick, `\`…): a path with any
/// of them is single-quoted (review FOL-8, as ccview's `shlex.quote`).
const SHELL_CHARS: &str = "$`\"'\\!*?[]{}()<>|&;#~\t\n";

/// The command a hook runs for `program` (an absolute path: hooks may not have the
/// user's PATH): `<program> hook`; on Unix the path in single quotes when it has a
/// character a shell reads (a `'` written `'\''`); in double quotes when it has spaces
/// (and always so on Windows, whose paths hold `\` and whose shell has no single quotes).
pub fn command_for(program: &str) -> String {
    if cfg!(unix) && program.chars().any(|c| SHELL_CHARS.contains(c)) {
        format!("'{}' hook", program.replace('\'', r"'\''"))
    } else if program.contains(' ') {
        format!("\"{program}\" hook")
    } else {
        format!("{program} hook")
    }
}

/// The `settings.json` fragment that registers `command` (from [`command_for`]) for the
/// events in [`EVENTS`]; `carry_over` adds `--carry-over` on SessionStart.
pub fn snippet(command: &str, carry_over: bool) -> Value {
    let entry = |cmd: &str| json!([{"hooks": [{"type": "command", "command": cmd, "timeout": 5}]}]);
    let start = if carry_over {
        format!("{command} --carry-over")
    } else {
        command.to_string()
    };
    json!({"hooks": {
        "SessionStart": entry(&start),
        "Notification": entry(command),
        "Stop": entry(command),
        "SessionEnd": entry(command),
    }})
}

/// The hook a command string is, when it is ours: `<path to ccboard> hook` or
/// `<path to ccboard> hook --carry-over`, the path maybe quoted. A command of someone
/// else's that happens to end in " hook" is not ours: the program must be `ccboard`.
pub fn parse(command: &str) -> Option<Hook> {
    let cmd = command.trim();
    let (program, carry_over) = if let Some(p) = cmd.strip_suffix(" hook --carry-over") {
        (p, true)
    } else {
        (cmd.strip_suffix(" hook")?, false)
    };
    let program = program.trim();
    let program = if let Some(quoted) = program
        .strip_prefix('\'')
        .and_then(|p| p.strip_suffix('\''))
    {
        quoted.replace(r"'\''", "'")
    } else {
        program
            .strip_prefix('"')
            .and_then(|p| p.strip_suffix('"'))
            .unwrap_or(program)
            .to_string()
    };
    let name = Path::new(&program).file_name()?.to_str()?;
    (name == "ccboard" || name == "ccboard.exe").then(|| Hook {
        command: program.clone(),
        carry_over,
        missing: Vec::new(),
    })
}

/// The commands inside one entry of an event's list (`{"hooks": [{"command": …}]}`).
fn commands(entry: &Value) -> impl Iterator<Item = &str> {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|h| h.get("command").and_then(Value::as_str))
}

/// True when an entry holds one of our hooks.
fn has_ours(entry: &Value) -> bool {
    commands(entry).any(|c| parse(c).is_some())
}

/// `settings` with our entries added to every event that has none of ours yet; the
/// user's own hooks and other settings stay. A file that is not an object becomes one.
/// Returns whether anything changed.
pub fn merge(settings: Value, snippet: &Value) -> (Value, bool) {
    let wanted: Vec<(String, Vec<Value>)> = snippet
        .get("hooks")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(event, entries)| {
                    let list = entries.as_array().cloned().unwrap_or_default();
                    (event.clone(), list)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut settings = if settings.is_object() {
        settings
    } else {
        json!({})
    };
    let mut changed = false;
    if let Some(root) = settings.as_object_mut() {
        let hooks = root.entry("hooks").or_insert_with(|| json!({}));
        if !hooks.is_object() {
            *hooks = json!({});
        }
        if let Some(hooks) = hooks.as_object_mut() {
            for (event, entries) in wanted {
                let list = hooks.entry(event).or_insert_with(|| json!([]));
                if !list.is_array() {
                    *list = json!([]);
                }
                if let Some(list) = list.as_array_mut() {
                    if list.iter().any(has_ours) {
                        continue;
                    }
                    list.extend(entries);
                    changed = true;
                }
            }
        }
    }
    (settings, changed)
}

/// Our hook as registered, if any: its program (from the first of our entries found, in
/// the order of [`EVENTS`]), whether SessionStart carries the to-dos over, and the events
/// that have none of ours.
pub fn registered(settings: &Value) -> Option<Hook> {
    let hooks = settings.get("hooks")?.as_object()?;
    let mut found: Option<Hook> = None;
    let mut carry_over = false;
    let mut missing = Vec::new();
    for event in EVENTS {
        let mut ours = false;
        let list = hooks.get(event).and_then(Value::as_array);
        for entry in list.into_iter().flatten() {
            for cmd in commands(entry) {
                if let Some(h) = parse(cmd) {
                    ours = true;
                    carry_over |= h.carry_over;
                    if found.is_none() {
                        found = Some(h);
                    }
                }
            }
        }
        if !ours {
            missing.push(event.to_string());
        }
    }
    found.map(|h| Hook {
        command: h.command,
        carry_over,
        missing,
    })
}

/// `settings` without our hooks: each of our commands taken out of its entry, an entry
/// left with no command removed, an event left with no entry removed, and `hooks` removed
/// when it is empty. The user's own hooks and other settings stay. Returns whether
/// anything changed.
pub fn remove(mut settings: Value) -> (Value, bool) {
    let mut changed = false;
    let mut now_empty = false;
    if let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) {
        let mut emptied: Vec<String> = Vec::new();
        for (event, list) in hooks.iter_mut() {
            let Some(list) = list.as_array_mut() else {
                continue;
            };
            let before = list.len();
            // only an entry that held ours is taken out when it is left empty: a user's
            // own `{"hooks": []}` stays (review FOL-9)
            let held: Vec<bool> = list.iter().map(has_ours).collect();
            for entry in list.iter_mut() {
                if !has_ours(entry) {
                    continue;
                }
                if let Some(inner) = entry.get_mut("hooks").and_then(Value::as_array_mut) {
                    inner.retain(|h| {
                        h.get("command")
                            .and_then(Value::as_str)
                            .and_then(parse)
                            .is_none()
                    });
                    changed = true;
                }
            }
            let mut i = 0;
            list.retain(|entry| {
                let was_ours = held[i];
                i += 1;
                !was_ours
                    || entry
                        .get("hooks")
                        .and_then(Value::as_array)
                        .is_none_or(|inner| !inner.is_empty())
            });
            if list.len() != before {
                changed = true;
            }
            if list.is_empty() && before > 0 {
                emptied.push(event.clone());
            }
        }
        // shift_remove keeps the order of what stays (remove is swap_remove with the
        // preserve_order feature; review FOL-9)
        for event in emptied {
            hooks.shift_remove(&event);
        }
        now_empty = hooks.is_empty();
    }
    if changed
        && now_empty
        && let Some(root) = settings.as_object_mut()
    {
        root.shift_remove("hooks");
    }
    (settings, changed)
}
