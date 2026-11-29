//! The desktop app's `Shell` (PLAN 7.7, section 10 item 4): the tray follows the state
//! (step 4.1); notifications, the system browser and a save dialog (step 4.2).
//!
//! The hub calls these from its own thread while it holds its lock, and the tray menu's
//! handlers on the main thread take that lock too: so nothing here waits for the main
//! thread. Each action is handed to it (or to the dialog's callback) and returns at once.

use std::path::PathBuf;

use ccboard_core::follow::LiveState;
use ccboard_core::shell::Shell;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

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

/// The board window is on screen and in front: the strip and the pane edges already say
/// it, so no notification (additions.md 2.2).
fn board_in_front(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| {
        w.is_visible().unwrap_or(false)
            && w.is_focused().unwrap_or(false)
            && !w.is_minimized().unwrap_or(false)
    })
}

impl Shell for AppShell {
    /// The title and body are the hub's (protocol/notify.rs): a state and a pane name.
    /// A click brings the app to the front (macOS); no turn is passed (additions.md 2.2).
    fn notify(&self, title: &str, body: &str, _session: &str, _turn: u32) {
        let app = self.app.clone();
        let (title, body) = (title.to_string(), body.to_string());
        let _ = self.app.run_on_main_thread(move || {
            if board_in_front(&app) {
                return;
            }
            let _ = app.notification().builder().title(title).body(body).show();
        });
    }

    fn open_url(&self, url: &str) {
        // the server only passes http and https addresses (protocol/requests.rs)
        let _ = self.app.opener().open_url(url, None::<&str>);
    }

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

    /// Asks where to save and writes the file there once the user chose. Returns at once
    /// with `None`: the dialog is not waited for (see the module comment).
    fn save_file(&self, name: &str, content: &[u8]) -> std::io::Result<Option<PathBuf>> {
        let content = content.to_vec();
        let mut dialog = self.app.dialog().file().set_file_name(name);
        if let Some(window) = self.app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        dialog.save_file(move |path| {
            if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                let _ = std::fs::write(path, content);
            }
        });
        Ok(None)
    }
}
