//! A tool call's outcome in one word, shared by several slices.

use serde::{Deserialize, Serialize};

use crate::model::{ErrorKind, ToolResult};

/// How a tool call ended (or that it has not).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallStatus {
    /// No result yet.
    #[default]
    Running,
    /// No result ever arrived: a newer turn started.
    Stale,
    /// It worked.
    Ok,
    /// It failed.
    Error,
    /// A non-zero exit that is not a failure ("No matches found").
    Note,
    /// The user or a rule refused it.
    Denied,
    /// The user interrupted it.
    Interrupted,
}

/// The status a result gives its call.
pub fn result_status(result: Option<&ToolResult>) -> CallStatus {
    let Some(r) = result else {
        return CallStatus::Running;
    };
    if r.interrupted {
        CallStatus::Interrupted
    } else if r.is_error {
        if r.error_kind == ErrorKind::Denied {
            CallStatus::Denied
        } else {
            CallStatus::Error
        }
    } else if r.benign_nonzero.is_some() {
        CallStatus::Note
    } else {
        CallStatus::Ok
    }
}
