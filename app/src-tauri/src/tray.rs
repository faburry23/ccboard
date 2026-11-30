//! The tray (menu bar) icon and its menu (PLAN 3.7, section 10 item 3).

use std::sync::Arc;

use ccboard_core::follow::LiveState;
use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::Hub;
use ccboard_core::store::{db, db_path, settings};
use serde_json::{Value, json};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

/// The tray icon's id.
pub const TRAY: &str = "main";

/// The icon for a state (icons/tray, drawn by scripts/tray-icons.py).
pub fn icon(state: LiveState) -> Image<'static> {
    let bytes: &'static [u8] = match state {
        LiveState::Working => include_bytes!("../icons/tray/working.png"),
        LiveState::YourTurn => include_bytes!("../icons/tray/your_turn.png"),
        LiveState::NeedsApproval => include_bytes!("../icons/tray/needs_approval.png"),
        LiveState::NeedsInput => include_bytes!("../icons/tray/needs_input.png"),
        LiveState::NotRunning => include_bytes!("../icons/tray/not_running.png"),
    };
    Image::from_bytes(bytes).expect("a tray icon is a valid PNG")
}

/// The words a state shows as the icon's tooltip.
pub fn tooltip(state: LiveState) -> &'static str {
    match state {
        LiveState::Working => "ccboard · working",
        LiveState::YourTurn => "ccboard · your turn",
        LiveState::NeedsApproval => "ccboard · needs approval",
        LiveState::NeedsInput => "ccboard · needs input",
        LiveState::NotRunning => "ccboard · not running",
    }
}

/// Show the board's window, and act on it by its `#fragment` when asked ("sessions", or
/// the menu bar's grammar: `#screen/help`, `#key/zoom`… PLAN 9.1).
pub fn show<R: tauri::Runtime>(app: &AppHandle<R>, action: Option<&str>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
    if let Some(action) = action {
        let _ = window.eval(format!("location.hash = {}", json!(action)));
    }
}

/// Keep the recording setting where the board's settings screen reads it too.
fn save_recording(dirs: &Dirs, on: bool) {
    if let Ok(conn) = db::open(&db_path(&dirs.app)) {
        let _ = settings::put(&conn, &[("recording".to_string(), Value::Bool(on))].into());
    }
}

/// Create the tray icon and its menu: Open board, Sessions, Recording, Launch at login, Quit.
pub fn create(app: &AppHandle, hub: Arc<Hub>, dirs: Dirs) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open board", true, None::<&str>)?;
    let sessions = MenuItem::with_id(app, "sessions", "Sessions…", true, None::<&str>)?;
    let recording = CheckMenuItem::with_id(
        app,
        "recording",
        "Recording",
        true,
        hub.recording(),
        None::<&str>,
    )?;
    let login = app.autolaunch().is_enabled().unwrap_or(false);
    let at_login =
        CheckMenuItem::with_id(app, "login", "Launch at login", true, login, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit ccboard", true, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&open, &sessions, &line, &recording, &at_login, &quit],
    )?;
    TrayIconBuilder::with_id(TRAY)
        .icon(icon(LiveState::NotRunning))
        .tooltip(tooltip(LiveState::NotRunning))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show(app, None),
            "sessions" => show(app, Some("sessions")),
            "recording" => {
                let on = !hub.recording();
                hub.set_recording(on);
                save_recording(&dirs, on);
                let _ = recording.set_checked(on);
            }
            "login" => {
                let auto = app.autolaunch();
                let on = !auto.is_enabled().unwrap_or(false);
                let _ = if on { auto.enable() } else { auto.disable() };
                let _ = at_login.set_checked(auto.is_enabled().unwrap_or(false));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle(), None);
            }
        })
        .build(app)?;
    Ok(())
}
