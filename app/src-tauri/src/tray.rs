//! The tray (menu bar) icon and its menu (PLAN 3.7, section 10 item 3).

use std::sync::Arc;

use ccboard_core::follow::LiveState;
use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::Hub;
use ccboard_core::shell::{TrayInfo, Waiting};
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

/// A state in capitals, as the strip says it.
fn word(state: LiveState) -> &'static str {
    match state {
        LiveState::Working => "WORKING",
        LiveState::YourTurn => "YOUR TURN",
        LiveState::NeedsApproval => "NEEDS APPROVAL",
        LiveState::NeedsInput => "NEEDS INPUT",
        LiveState::NotRunning => "NOT RUNNING",
    }
}

/// "45s", "1m20s", "2h05m".
fn elapsed(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m{:02}s", s / 60, s % 60),
        _ => format!("{}h{:02}m", s / 3600, (s % 3600) / 60),
    }
}

/// The tray's two glance lines (phase 9.2c): "WORKING · 1m20s · claude_visual · turn 14"
/// and "Question open · 3 options", "Approval needed" or "". Built from the TrayInfo's
/// fields only: never a command or a question's text.
pub fn glance(info: &TrayInfo, now_ms: i64) -> (String, String) {
    let mut first = vec![word(info.state).to_string()];
    if let Some(since) = info.since {
        first.push(elapsed(now_ms - since));
    }
    if !info.project.is_empty() {
        first.push(info.project.clone());
    }
    if info.turn > 0 {
        first.push(format!("turn {}", info.turn));
    }
    let second = match info.waiting {
        Some(Waiting::Approval) => "Approval needed".to_string(),
        Some(Waiting::Question { options: 1 }) => "Question open · 1 option".to_string(),
        Some(Waiting::Question { options }) => format!("Question open · {options} options"),
        None => String::new(),
    };
    (first.join(" · "), second)
}

/// The tray menu's two glance lines, kept to change their text.
pub struct Glance<R: tauri::Runtime>(pub MenuItem<R>, pub MenuItem<R>);

/// The tray's Recording item, kept so it follows a change made in the board's settings
/// (3.6, `AppShell::recording`).
pub struct RecordingItem(pub CheckMenuItem<tauri::Wry>);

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
    // phase 9.2c: two disabled lines on top, changed by AppShell::set_tray
    let state = MenuItem::with_id(app, "glance-1", "NOT RUNNING", false, None::<&str>)?;
    let waiting = MenuItem::with_id(app, "glance-2", "", false, None::<&str>)?;
    let line2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &state, &waiting, &line2, &open, &sessions, &line, &recording, &at_login, &quit,
        ],
    )?;
    app.manage(Glance(state, waiting));
    app.manage(RecordingItem(recording.clone()));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glance_says_the_state_and_where_only() {
        let at = 1_700_000_000_000;
        let info = TrayInfo {
            state: LiveState::Working,
            since: Some(at),
            project: "claude_visual".into(),
            turn: 14,
            waiting: None,
        };
        assert_eq!(
            glance(&info, at + 80_000),
            (
                "WORKING · 1m20s · claude_visual · turn 14".to_string(),
                String::new()
            )
        );
        let asking = TrayInfo {
            state: LiveState::NeedsInput,
            waiting: Some(Waiting::Question { options: 3 }),
            ..info.clone()
        };
        assert_eq!(
            glance(&asking, at + 7_500_000).1,
            "Question open · 3 options"
        );
        assert_eq!(
            glance(&asking, at + 7_500_000).0,
            "NEEDS INPUT · 2h05m · claude_visual · turn 14"
        );
        let approval = TrayInfo {
            state: LiveState::NeedsApproval,
            waiting: Some(Waiting::Approval),
            since: None,
            project: String::new(),
            turn: 0,
        };
        assert_eq!(
            glance(&approval, at),
            ("NEEDS APPROVAL".to_string(), "Approval needed".to_string())
        );
    }
}
