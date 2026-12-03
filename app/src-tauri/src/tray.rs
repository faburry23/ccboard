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

/// The tray's Launch at login item, kept so it follows the board's settings (review
/// BRD-2, `AppShell::launch_at_login`).
pub struct LoginItem(pub CheckMenuItem<tauri::Wry>);

/// Turn the login item on or off; what it is afterwards (the system's word).
pub fn set_launch_at_login(app: &AppHandle, on: bool) -> bool {
    let auto = app.autolaunch();
    let done = if on { auto.enable() } else { auto.disable() };
    if let Err(e) = done {
        tracing::warn!(error = %e, "launch at login not changed");
    }
    auto.is_enabled().unwrap_or(false)
}

/// Keep the launch-at-login setting as the system has it, where the board's settings
/// screen reads it (review BRD-2). Off the main thread: it opens the database.
pub fn save_launch_at_login(dirs: &Dirs, on: bool) {
    let dirs = dirs.clone();
    let spawned = std::thread::Builder::new()
        .name("ccboard-login-setting".into())
        .spawn(move || {
            if let Ok(conn) = db::open(&db_path(&dirs.app)) {
                // off is the default, which the settings table does not store
                let value = if on { Value::Bool(true) } else { Value::Null };
                let value = [("launch_at_login".to_string(), value)].into();
                let _ = settings::put(&conn, &value);
            }
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "tray: cannot save the launch at login setting");
    }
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

/// The tray's Recording item: turn recording over, keep the setting, then `done` with
/// the new value. On a thread of its own: the hub's lock may be held for a while, and the
/// menu's handler runs on the app's main thread (review SYS-5).
fn toggle_recording(hub: Arc<Hub>, dirs: Dirs, done: impl FnOnce(bool) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("ccboard-tray-recording".into())
        .spawn(move || {
            let on = !hub.recording();
            hub.set_recording(on);
            save_recording(&dirs, on);
            done(on);
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "tray: cannot start the recording toggle");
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
    // off unless the user turned it on; the settings screen shows what the system has
    let login = app.autolaunch().is_enabled().unwrap_or(false);
    save_launch_at_login(&dirs, login);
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
    app.manage(LoginItem(at_login.clone()));
    TrayIconBuilder::with_id(TRAY)
        .icon(icon(LiveState::NotRunning))
        .tooltip(tooltip(LiveState::NotRunning))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show(app, None),
            "sessions" => show(app, Some("sessions")),
            "recording" => {
                let (item, app) = (recording.clone(), app.clone());
                toggle_recording(hub.clone(), dirs.clone(), move |on| {
                    // the tick is set on the main thread, as the menu wants
                    let _ = app.run_on_main_thread(move || {
                        let _ = item.set_checked(on);
                    });
                });
            }
            "login" => {
                let on = !app.autolaunch().is_enabled().unwrap_or(false);
                let now = set_launch_at_login(app, on);
                let _ = at_login.set_checked(now);
                save_launch_at_login(&dirs, now);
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

    #[cfg(unix)]
    #[test]
    fn the_recording_item_never_waits_for_a_busy_hub() {
        // review SYS-5: the handler took the hub's lock on the app's main thread. Here the
        // hub is held by a project listing whose `git` hangs until the gate opens.
        use ccboard_core::follow::locator::encode_project;
        use ccboard_core::protocol::hub::HubConfig;
        use ccboard_core::shell::NoopShell;
        use std::os::unix::fs::PermissionsExt;
        use std::time::{Duration, Instant};
        let root = std::env::temp_dir().join(format!("ccboard-tray-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(&root).unwrap();
        struct Gate(std::path::PathBuf);
        impl Drop for Gate {
            fn drop(&mut self) {
                let _ = std::fs::write(self.0.join("open"), "");
            }
        }
        let gate = Gate(root.clone());
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let script = format!(
            "#!/bin/sh\n: > '{d}/started'\nwhile [ ! -e '{d}/open' ] && [ -d '{d}' ]; do sleep 0.02; done\nexit 1\n",
            d = root.display()
        );
        std::fs::write(bin.join("git"), script).unwrap();
        std::fs::set_permissions(bin.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        // SAFETY: no other test in this binary runs git or reads PATH
        unsafe { std::env::set_var("PATH", path) };
        let dirs = Dirs {
            claude: root.join("claude"),
            app: root.join("app"),
        };
        let project = root.join("proj");
        let logs = dirs.claude.join("projects").join(encode_project(&project));
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/mixed.jsonl");
        let text = std::fs::read_to_string(fixture).unwrap();
        std::fs::write(
            logs.join("s1.jsonl"),
            text.replace("/Users/dev/demo", &project.to_string_lossy()),
        )
        .unwrap();
        let hub = Hub::new(HubConfig {
            dirs: dirs.clone(),
            project,
            record: false,
            forced_off: false,
            shell: Arc::new(NoopShell),
        });
        let (id, _rx) = hub.connect();
        hub.receive(
            id,
            r#"{"type": "subscribe", "sub": "main", "project": null, "history": "tail"}"#,
        );
        let listing = {
            let hub = hub.clone();
            std::thread::spawn(move || {
                hub.receive(id, r#"{"type": "project_files", "sub": "main"}"#)
            })
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while !root.join("started").exists() {
            assert!(Instant::now() < deadline, "git never started");
            std::thread::sleep(Duration::from_millis(5)); // the poll interval, not a wait
        }
        let (returned, handler_done) = std::sync::mpsc::channel();
        let (toggled, toggled_rx) = std::sync::mpsc::channel();
        {
            let (hub, dirs) = (hub.clone(), dirs.clone());
            std::thread::spawn(move || {
                toggle_recording(hub, dirs, move |on| {
                    let _ = toggled.send(on);
                });
                let _ = returned.send(());
            });
        }
        let quick = handler_done.recv_timeout(Duration::from_secs(3));
        drop(gate);
        assert!(quick.is_ok(), "the tray's handler waited for the busy hub");
        // once the hub is free, recording is on and the menu is told
        assert_eq!(toggled_rx.recv_timeout(Duration::from_secs(15)), Ok(true));
        assert!(hub.recording());
        listing.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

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
