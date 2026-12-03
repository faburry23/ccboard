//! Small helpers for the text inside log lines.

use serde_json::Value;

/// The trimmed text between `<name>` and `</name>`, if both are there.
pub fn tag(text: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(text[start..end].trim().to_string())
}

/// A message or tool-result content (a string or a list of blocks) flattened to text.
pub fn text_of(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => {
            let parts: Vec<String> = blocks.iter().filter_map(block_text).collect();
            parts.join("\n")
        }
        _ => String::new(),
    }
}

fn block_text(block: &Value) -> Option<String> {
    match block.get("type")?.as_str()? {
        "text" => Some(str_of(block, "text").to_string()),
        "tool_reference" => {
            let name = block
                .get("tool_name")
                .and_then(Value::as_str)
                .unwrap_or("?");
            Some(format!("[tool: {name}]"))
        }
        _ => None,
    }
}

/// Number of `image` blocks in a content list.
pub fn count_images(content: Option<&Value>) -> u32 {
    let Some(Value::Array(blocks)) = content else {
        return 0;
    };
    let images = blocks.iter().filter(|b| block_type(b) == Some("image"));
    images.count() as u32
}

/// A block's `type`, when it is an object with a string `type`.
pub fn block_type(block: &Value) -> Option<&str> {
    block.get("type")?.as_str()
}

/// A string field, or "" when it is missing or not a string.
pub fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// A string field, or `None` when it is missing, empty or not a string.
pub fn opt_str(value: &Value, key: &str) -> Option<String> {
    let s = value.get(key)?.as_str()?;
    (!s.is_empty()).then(|| s.to_string())
}

/// True when the field is JSON `true` (or any truthy value the log may use).
pub fn truthy(value: &Value, key: &str) -> bool {
    match value.get(key) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// True when the field is JSON `true` or the string `"true"` (any case): a flag in a
/// tool's input, which real logs write either way (`run_in_background: "true"`, review
/// LEAD-1). Unlike [`truthy`], `"false"` is false.
pub fn flag(value: &Value, key: &str) -> bool {
    match value.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.trim().eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// A number field as u64 (floats truncated, negatives and junk as 0).
pub fn u64_of(value: &Value, key: &str) -> u64 {
    match value.get(key) {
        Some(Value::Number(n)) => n
            .as_u64()
            .or_else(|| n.as_f64().map(|f| f.max(0.0) as u64))
            .unwrap_or(0),
        _ => 0,
    }
}

/// A string, number or boolean as text; `None` for anything else.
pub fn value_str(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The first `max` characters of `text`, cut on a character boundary.
pub fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tag_finds_the_inner_text() {
        let text = "<command-name>/model</command-name>\n<command-args>opus</command-args>";
        assert_eq!(tag(text, "command-name").as_deref(), Some("/model"));
        assert_eq!(tag(text, "command-args").as_deref(), Some("opus"));
        assert_eq!(tag(text, "missing"), None);
    }

    #[test]
    fn text_of_joins_text_blocks_and_names_tool_references() {
        let content = json!([
            {"type": "text", "text": "a"},
            {"type": "image"},
            {"type": "tool_reference", "tool_name": "Bash"},
            "junk"
        ]);
        assert_eq!(text_of(Some(&content)), "a\n[tool: Bash]");
        assert_eq!(count_images(Some(&content)), 1);
        assert_eq!(text_of(Some(&json!(3))), "");
    }

    #[test]
    fn clip_respects_characters() {
        assert_eq!(clip("héllo", 2), "hé");
    }
}
