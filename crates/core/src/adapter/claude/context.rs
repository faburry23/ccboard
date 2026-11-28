//! Attachments and state lines that say what Claude has loaded: model, mode, permission
//! mode, skills, MCP servers, instruction files, agents, environment.

use serde_json::Value;

use crate::model::{ContextInfo, ContextKind};

/// The context an attachment describes, if it describes any.
pub fn from_attachment(kind: &str, a: &Value) -> Option<ContextInfo> {
    let info = |kind, items: Vec<String>, removed: Vec<String>| ContextInfo {
        kind,
        text: String::new(),
        items,
        removed,
    };
    match kind {
        "model" => model(a),
        "skill_listing" => Some(info(ContextKind::Skills, names(a.get("names")), Vec::new())),
        "invoked_skills" => {
            let used = skill_names(a.get("skills"));
            (!used.is_empty()).then(|| info(ContextKind::SkillUsed, used, Vec::new()))
        }
        "mcp_instructions_delta" => Some(info(
            ContextKind::Mcp,
            names(a.get("addedNames")),
            names(a.get("removedNames")),
        )),
        "agent_listing_delta" => Some(info(
            ContextKind::Agents,
            names(a.get("addedTypes")),
            names(a.get("removedTypes")),
        )),
        "instructions" => {
            let files = instruction_files(a.get("files"));
            (!files.is_empty()).then(|| info(ContextKind::Instructions, files, Vec::new()))
        }
        "environment" => Some(info(
            ContextKind::Environment,
            environment(a.get("snapshot")),
            Vec::new(),
        )),
        _ => None,
    }
}

/// A `mode` or `permission-mode` line.
pub fn from_state_line(kind: ContextKind, value: &str) -> ContextInfo {
    ContextInfo {
        kind,
        text: String::new(),
        items: vec![value.to_string()],
        removed: Vec::new(),
    }
}

fn model(a: &Value) -> Option<ContextInfo> {
    let identity = a.get("identity")?;
    let id = identity
        .get("modelId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let name = identity
        .get("marketingName")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let name = name.or((!id.is_empty()).then_some(id))?;
    Some(ContextInfo {
        kind: ContextKind::Model,
        text: id.to_string(),
        items: vec![name.to_string()],
        removed: Vec::new(),
    })
}

fn names(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(list)) = value else {
        return Vec::new();
    };
    list.iter().map(display).collect()
}

fn skill_names(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(skills)) = value else {
        return Vec::new();
    };
    skills
        .iter()
        .filter_map(|s| s.get("name").filter(|n| !n.is_null() && *n != ""))
        .map(display)
        .collect()
}

fn instruction_files(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(files)) = value else {
        return Vec::new();
    };
    let file = |f: &Value| {
        let path = f.get("path").filter(|p| !p.is_null() && *p != "")?;
        Some(match f.get("type").filter(|t| !t.is_null() && *t != "") {
            Some(kind) => format!("{} ({})", display(path), display(kind)),
            None => display(path),
        })
    };
    files.iter().filter_map(file).collect()
}

/// "key: value" for the snapshot's plain values (the scratchpad path is left out).
fn environment(snapshot: Option<&Value>) -> Vec<String> {
    let Some(Value::Object(map)) = snapshot else {
        return Vec::new();
    };
    map.iter()
        .filter(|(k, v)| {
            *k != "scratchpadDirectory"
                && (v.is_string() || v.is_boolean() || v.is_i64() || v.is_u64())
        })
        .map(|(k, v)| format!("{k}: {}", display(v)))
        .collect()
}

/// A value as text: strings without quotes, anything else as JSON.
fn display(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
