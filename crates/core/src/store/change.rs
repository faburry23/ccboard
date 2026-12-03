//! One change from an archived session, for the history pane (additions.md 1.3, the
//! reference's `history.show_diff`): the diff a call made to a file, rebuilt from that
//! session's archived log.

use std::path::Path;

use crate::adapter::Adapter;
use crate::adapter::claude::ClaudeAdapter;
use crate::model::EventBody;
use crate::state::diff::{FileDiff, diffs_for};

/// The diffs `call_id` made to `path` in the archived log, or None when the log is gone.
pub fn change(archive_log: &Path, call_id: &str, path: &str) -> Option<Vec<FileDiff>> {
    let bytes = std::fs::read(archive_log).ok()?;
    let mut adapter = ClaudeAdapter::new();
    let (mut call, mut result) = (None, None);
    for e in bytes
        .split_inclusive(|b| *b == b'\n')
        .flat_map(|l| adapter.feed(l))
    {
        match e.body {
            EventBody::ToolCall(c) if c.id == call_id => call = Some(c),
            EventBody::ToolResult(r) if r.tool_use_id == call_id => {
                result = Some(r);
                break;
            }
            _ => {}
        }
    }
    let call = call?;
    let diffs = diffs_for(&call, result.as_ref());
    // `path` is normalized (file_versions), the tool's file_path may not be (review STO-11)
    let path = crate::state::turns::normalize(path);
    Some(
        diffs
            .into_iter()
            .filter(|d| crate::state::turns::normalize(&d.path) == path)
            .collect(),
    )
}
