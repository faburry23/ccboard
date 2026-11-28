//! Every WebFetch and WebSearch, with what came back.

use serde::Serialize;
use serde_json::Value;

use super::status::{CallStatus, result_status};
use super::{Delta, Slice, upsert};
use crate::model::{Event, EventBody};

/// The web tools.
pub const WEB_TOOLS: [&str; 2] = ["WebFetch", "WebSearch"];
/// Search results kept per search.
pub const SHOW_RESULTS: usize = 5;

/// One fetch or search.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct WebEntry {
    /// The call id.
    pub call_id: String,
    /// `WebFetch` or `WebSearch`.
    pub tool: String,
    /// The turn.
    pub turn: u32,
    /// The call's log line.
    pub seq: u64,
    /// The URL fetched or the query searched.
    pub target: String,
    /// The URL's host (fetches).
    pub host: Option<String>,
    /// How it ended.
    pub status: CallStatus,
    /// Milliseconds it took.
    pub duration_ms: Option<u64>,
    /// The HTTP status code (fetches).
    pub code: Option<i64>,
    /// Bytes fetched.
    pub bytes: Option<u64>,
    /// The first search results: (title, url).
    pub hits: Vec<(String, String)>,
}

/// The web slice.
#[derive(Debug, Default, Serialize)]
pub struct Web {
    entries: Vec<WebEntry>,
}

impl Web {
    /// Every entry, oldest first.
    pub fn all(&self) -> &[WebEntry] {
        &self.entries
    }
}

/// The host of a URL.
pub fn host(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty()).then(|| host.to_string())
}

fn hits(data: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    let Some(Value::Array(groups)) = data.get("results") else {
        return Vec::new();
    };
    let items = groups
        .iter()
        .filter_map(|g| g.get("content")?.as_array())
        .flatten();
    let hit = |item: &Value| {
        let url = item.get("url")?.as_str()?.to_string();
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(&url)
            .to_string();
        Some((title, url))
    };
    items.filter_map(hit).take(SHOW_RESULTS).collect()
}

impl Slice for Web {
    const NAME: &'static str = "web";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::ToolCall(c) if WEB_TOOLS.contains(&c.name.as_str()) => {
                let key = if c.name == "WebFetch" { "url" } else { "query" };
                let target = c
                    .input
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let entry = WebEntry {
                    call_id: c.id.clone(),
                    tool: c.name.clone(),
                    turn: event.turn,
                    seq: event.seq,
                    host: (c.name == "WebFetch").then(|| host(&target)).flatten(),
                    target,
                    ..WebEntry::default()
                };
                self.entries.push(entry.clone());
                vec![upsert(Self::NAME, &entry.call_id, &entry)]
            }
            EventBody::ToolResult(r) => {
                let Some(e) = self.entries.iter_mut().find(|e| e.call_id == r.tool_use_id) else {
                    return Vec::new();
                };
                e.status = result_status(Some(r));
                let ms = r.data.get("durationMs").and_then(Value::as_u64);
                let secs = r
                    .data
                    .get("durationSeconds")
                    .and_then(Value::as_f64)
                    .map(|s| (s * 1000.0) as u64);
                e.duration_ms = ms.or(secs).or(r.duration_ms);
                e.code = r.data.get("code").and_then(Value::as_i64);
                e.bytes = r.data.get("bytes").and_then(Value::as_u64);
                e.hits = hits(&r.data);
                vec![upsert(Self::NAME, &e.call_id, &*e)]
            }
            _ => Vec::new(),
        }
    }
}
