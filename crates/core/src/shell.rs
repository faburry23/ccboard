//! Native actions the board asks for through frames (PLAN 7.7). The desktop app
//! implements them with Tauri plugins; `ccboard serve` and tests use [`NoopShell`].

use std::path::PathBuf;

use crate::follow::LiveState;

/// What the host can do that a web page cannot.
pub trait Shell: Send + Sync {
    /// Show a system notification; clicking it opens the board on that session and turn.
    fn notify(&self, title: &str, body: &str, session: &str, turn: u32);
    /// Open a URL in the system browser.
    fn open_url(&self, url: &str);
    /// Show Claude's state in the tray icon.
    fn set_tray_state(&self, state: LiveState);
    /// Ask where to save a file and save it; `None` when the user cancelled.
    fn save_file(&self, suggested_name: &str, content: &[u8]) -> std::io::Result<Option<PathBuf>>;
}

/// A shell that does nothing (the browser downloads exports itself).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopShell;

impl Shell for NoopShell {
    fn notify(&self, _title: &str, _body: &str, _session: &str, _turn: u32) {}
    fn open_url(&self, _url: &str) {}
    fn set_tray_state(&self, _state: LiveState) {}
    fn save_file(
        &self,
        _suggested_name: &str,
        _content: &[u8],
    ) -> std::io::Result<Option<PathBuf>> {
        Ok(None)
    }
}
