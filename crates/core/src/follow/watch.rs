//! Wake up when a watched folder changes, or after a timeout. File-system
//! notifications keep a quiet session at 0 % CPU; when watching fails, the caller
//! falls back to polling every second.

use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// How often to look when file-system notifications are not available.
pub const POLL_FALLBACK: Duration = Duration::from_secs(1);

/// Notices changes in a few folders.
pub struct Watch {
    _watcher: Option<RecommendedWatcher>,
    rx: Receiver<()>,
    /// True when every folder is watched; false means the caller must poll.
    pub watching: bool,
}

/// Watch each folder (not recursively) and send `()` into `tx` on every change. The
/// watcher stops when it is dropped. The flag is true when every folder is watched.
pub fn watch_into(
    folders: &[&Path],
    tx: std::sync::mpsc::Sender<()>,
) -> (Option<RecommendedWatcher>, bool) {
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok() {
            let _ = tx.send(());
        }
    });
    let Ok(mut watcher) = watcher else {
        return (None, false);
    };
    let watched = folders
        .iter()
        .filter(|f| watcher.watch(f, RecursiveMode::NonRecursive).is_ok())
        .count();
    (Some(watcher), watched == folders.len())
}

impl Watch {
    /// Watches each folder (not recursively). A folder that does not exist yet is not
    /// watched, and `watching` is false.
    pub fn new(folders: &[&Path]) -> Self {
        let (tx, rx) = channel();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if event.is_ok() {
                let _ = tx.send(());
            }
        });
        let Ok(mut watcher) = watcher else {
            return Self {
                _watcher: None,
                rx,
                watching: false,
            };
        };
        let watched = folders
            .iter()
            .filter(|f| watcher.watch(f, RecursiveMode::NonRecursive).is_ok())
            .count();
        Self {
            _watcher: Some(watcher),
            rx,
            watching: watched == folders.len(),
        }
    }

    /// Waits until something changed (true) or `timeout` passed (false). Several
    /// changes that arrived together count as one.
    pub fn wait(&self, timeout: Duration) -> bool {
        let timeout = if self.watching {
            timeout
        } else {
            timeout.min(POLL_FALLBACK)
        };
        match self.rx.recv_timeout(timeout) {
            Ok(()) => {
                while self.rx.try_recv().is_ok() {}
                true
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => false,
        }
    }
}
