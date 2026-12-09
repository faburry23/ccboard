//! The desktop app (PLAN section 10, step 4.1): it starts the ccboard server inside its
//! own process on 127.0.0.1 with a random token, opens its window on the board the
//! server serves, keeps a tray icon that follows Claude's state, remembers the window,
//! runs once, and can start at login (step 4.1); it shows notifications, opens links in
//! the system browser and saves exports (step 4.2). The board never uses Tauri IPC (PLAN 4.1).

mod hook_menu;
mod menu;
mod shell;
mod tray;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use ccboard_core::paths::Dirs;
use ccboard_core::store::settings;
use ccboard_serve::{Running, ServeConfig};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

/// The board's address for the window: the server's page with the token, following the
/// newest live session (the app has no project folder of its own).
/// `app=1` tells the board to send links and saved files through the server's `shell`
/// frame, since this webview opens neither.
pub fn board_url(addr: SocketAddr, token: &str) -> String {
    format!("http://{addr}/?token={token}&follow=any&app=1")
}

/// The server, kept for as long as the app runs.
struct Server(Mutex<Option<Running>>);

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let dirs = Dirs::from_env();
    let home = std::env::home_dir().unwrap_or_default();
    let running = ccboard_serve::start(ServeConfig {
        dirs: dirs.clone(),
        project: home,
        record: settings::recording(&dirs.app),
        forced_off: false,
        port: 0,
        allow: Vec::new(),
        shell: Arc::new(shell::AppShell::new(app.handle().clone())),
        hello_timeout: ccboard_serve::HELLO_TIMEOUT,
    })?;
    let url = board_url(running.addr, &running.token);
    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse()?))
        .title("ccboard")
        .inner_size(1280.0, 800.0)
        .min_inner_size(480.0, 320.0)
        // no webview zoom hotkeys: on macOS they are a script that needs Tauri IPC, which
        // the board does not use; the board does Cmd+ / Cmd- itself (ui_scale)
        .build()?;
    tray::create(app.handle(), running.hub.clone())?;
    menu::create(app.handle())?;
    // the hook is optional: one word at start only when ours points to a moved app (9.6c)
    hook_menu::check_moved(app.handle());
    app.manage(Server(Mutex::new(Some(running))));
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_dir = ccboard_core::paths::app_dir();
    if ccboard_core::paths::debug_log(&app_dir, env!("CCBOARD_COMMIT")) {
        // the app's part of the header (owner's note 20)
        let webview = tauri::webview_version().unwrap_or_default();
        tracing::info!(webview, "the board's web view");
    }
    tauri::Builder::default()
        // one instance: a second launch shows the first one's window
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show(app, None)
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(setup)
        .on_window_event(|window, event| {
            // closing the window keeps the app in the tray
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("the app starts")
        .run(|app, event| match event {
            // no window left open is not a reason to quit: the tray stays
            RunEvent::ExitRequested {
                api, code: None, ..
            } => api.prevent_exit(),
            // the Dock icon clicked, or the app opened again: show the board if it was
            // hidden in the tray (a notification's click brings the app to the front)
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => tray::show(app, None),
            // Cmd+Q, the app menu's Quit and the tray's Quit all end here, on the main
            // thread: never wait long for the server, or the app hangs while quitting
            // (issues.md 1)
            RunEvent::Exit => {
                if let Some(server) = app.try_state::<Server>()
                    && let Some(running) = server.0.lock().ok().and_then(|mut s| s.take())
                {
                    let (done, stopped) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        running.stop();
                        let _ = done.send(());
                    });
                    let _ = stopped.recv_timeout(std::time::Duration::from_secs(2));
                }
                // a clean quit: the next start does not report this run as one that
                // never quit (owner's note 20)
                ccboard_core::diag::close_run(&ccboard_core::paths::app_dir());
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_opens_the_server_page_with_a_fresh_token() {
        let token = ccboard_serve::new_token();
        assert_eq!(token.len(), 64, "32 random bytes as hex");
        assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(token, ccboard_serve::new_token());
        let url = board_url("127.0.0.1:51234".parse().unwrap(), &token);
        assert_eq!(
            url,
            format!("http://127.0.0.1:51234/?token={token}&follow=any&app=1")
        );
    }

    #[test]
    fn every_state_has_a_tray_icon() {
        use ccboard_core::follow::LiveState::*;
        for state in [Working, YourTurn, NeedsApproval, NeedsInput, NotRunning] {
            assert_eq!(tray::icon(state).width(), 44);
            assert!(tray::tooltip(state).starts_with("ccboard · "));
        }
    }
}
