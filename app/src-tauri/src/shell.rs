//! The desktop app's `Shell` (PLAN 7.7): the tray follows the state (step 4.1);
//! notifications, opening URLs and saving files arrive with step 4.2.

use std::path::PathBuf;

use ccboard_core::follow::LiveState;
use ccboard_core::shell::Shell;
use tauri::AppHandle;

use crate::tray::{TRAY, icon, tooltip};

/// The Shell the server calls from its own threads.
pub struct AppShell {
    app: AppHandle,
}

impl AppShell {
    /// A shell for the running app.
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Shell for AppShell {
    fn notify(&self, _title: &str, _body: &str, _session: &str, _turn: u32) {}

    fn open_url(&self, _url: &str) {}

    fn set_tray_state(&self, state: LiveState) {
        // the hub's thread calls this; the tray belongs to the main thread
        let app = self.app.clone();
        let _ = self.app.run_on_main_thread(move || {
            if let Some(tray) = app.tray_by_id(TRAY) {
                let _ = tray.set_icon(Some(icon(state)));
                let _ = tray.set_tooltip(Some(tooltip(state)));
            }
        });
    }

    fn save_file(&self, _name: &str, _content: &[u8]) -> std::io::Result<Option<PathBuf>> {
        Ok(None)
    }
}
