//! The menu bar (PLAN 9.1, 3.6 "The menu bar"): ccboard, File, Edit, View, Window, Help.
//! Edit and Window are the system's; every other item acts the way the tray's Sessions
//! item does, through the board's `location.hash` (no Tauri IPC, section 4.1), with the
//! grammar of `app/src/shell/hash.ts`. Layouts are the presets: the saved ones live in the
//! database and stay in the pane menu (the menu is built once, at start). On Windows and
//! Linux Tauri draws the same menu inside the window.

use std::path::{Path, PathBuf};

use tauri::menu::{
    AboutMetadata, CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use crate::tray;

/// The items that open the data folder and the debug log, and the one that turns the log
/// on for the next start (9.13; no hash: the app does it).
const DATA_FOLDER: &str = "menu:data-folder";
const DEBUG_LOG: &str = "menu:debug-log";
const DEBUG_FLAG: &str = "menu:debug-flag";
/// Check for updates…: the releases page in the system browser, so ccboard itself asks
/// nothing (DECISIONS 2026-12-09; an updater is backlog note 32).
const UPDATES: &str = "menu:updates";
/// Where the releases are.
pub const RELEASES: &str = "https://github.com/faburry23/ccboard/releases";
/// Every item the app acts on itself (no hash): those four and the hook's (9.6c).
#[cfg(test)]
const APP_SIDE: [&str; 5] = [
    DATA_FOLDER,
    DEBUG_LOG,
    DEBUG_FLAG,
    UPDATES,
    crate::hook_menu::ID,
];

/// The tick item for the debug log flag, kept to follow the file.
struct FlagItem<R: Runtime>(CheckMenuItem<R>);

/// The View menu's layouts: the board's presets (`app/src/layout/tree.ts`).
pub const LAYOUTS: [&str; 6] = ["one", "two", "four", "eight", "twelve", "default"];

/// Every item that acts through the board: (submenu, label, the hash it sends).
pub fn items() -> Vec<(&'static str, String, String)> {
    let mut out: Vec<(&'static str, String, String)> = vec![
        ("ccboard", "Settings…".into(), "#screen/settings".into()),
        ("File", "Export…".into(), "#screen/export".into()),
        ("File", "Sessions…".into(), "#screen/sessions".into()),
        ("File", "Search…".into(), "#screen/search".into()),
        ("File", "Save layout as…".into(), "#menu/save_layout".into()),
        ("View", "Zoom pane".into(), "#key/zoom".into()),
        ("View", "Pane menu…".into(), "#key/pane_menu".into()),
        (
            "View",
            "Catch up (every pane)".into(),
            "#key/catch_up".into(),
        ),
        (
            "View",
            "Follow newest session".into(),
            "#key/follow_newest".into(),
        ),
        (
            "View",
            "Copy board as text".into(),
            "#key/copy_board".into(),
        ),
    ];
    // the saved layouts live in the database and the menu is built once: the first
    // item opens the board's own list, which has them; the presets follow
    out.push((
        "Layouts",
        "Saved layouts…".into(),
        "#menu/load_layout".into(),
    ));
    for name in LAYOUTS {
        out.push(("Layouts", name.into(), format!("#layout/{name}")));
    }
    for theme in ["system", "dark", "light"] {
        out.push(("Theme", theme.into(), format!("#theme/{theme}")));
    }
    for density in ["comfortable", "compact"] {
        out.push(("Density", density.into(), format!("#density/{density}")));
    }
    out.push(("Help", "ccboard Help".into(), "#screen/help".into()));
    out.push(("Help", "Keys".into(), "#screen/help/keys".into()));
    out
}

fn item<R: Runtime>(app: &AppHandle<R>, sub: &str) -> tauri::Result<Vec<MenuItem<R>>> {
    items()
        .into_iter()
        .filter(|(s, _, _)| *s == sub)
        .map(|(_, label, hash)| MenuItem::with_id(app, hash, label, true, None::<&str>))
        .collect()
}

fn refs<R: Runtime>(items: &[MenuItem<R>]) -> Vec<&dyn IsMenuItem<R>> {
    items.iter().map(|i| i as &dyn IsMenuItem<R>).collect()
}

/// The menu bar, set on the app.
pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let line = || PredefinedMenuItem::separator(app);
    let about = PredefinedMenuItem::about(
        app,
        Some("About ccboard"),
        Some(AboutMetadata {
            name: Some("ccboard".into()),
            version: Some(ccboard_core::VERSION.into()),
            ..Default::default()
        }),
    )?;
    let quit = PredefinedMenuItem::quit(app, Some("Quit ccboard"))?;
    let settings = item(app, "ccboard")?;
    let mut first: Vec<&dyn IsMenuItem<R>> = vec![&about];
    let sep1 = line()?;
    first.push(&sep1);
    first.extend(refs(&settings));
    let sep2 = line()?;
    first.push(&sep2);
    first.push(&quit);
    let ccboard = Submenu::with_items(app, "ccboard", true, &first)?;

    let file_items = item(app, "File")?;
    let close = PredefinedMenuItem::close_window(app, Some("Close Window"))?;
    let mut file_refs = refs(&file_items);
    let sep3 = line()?;
    file_refs.push(&sep3);
    file_refs.push(&close);
    let file = Submenu::with_items(app, "File", true, &file_refs)?;

    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &line()?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;

    let view_items = item(app, "View")?;
    let layouts = item(app, "Layouts")?;
    let themes = item(app, "Theme")?;
    let densities = item(app, "Density")?;
    let layouts = Submenu::with_items(app, "Layouts", true, &refs(&layouts))?;
    let themes = Submenu::with_items(app, "Theme", true, &refs(&themes))?;
    let densities = Submenu::with_items(app, "Density", true, &refs(&densities))?;
    let mut view_refs = refs(&view_items);
    view_refs.push(&layouts);
    view_refs.push(&themes);
    view_refs.push(&densities);
    let view = Submenu::with_items(app, "View", true, &view_refs)?;

    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;

    let help_items = item(app, "Help")?;
    let data = MenuItem::with_id(app, DATA_FOLDER, "Open data folder", true, None::<&str>)?;
    let log = MenuItem::with_id(app, DEBUG_LOG, "Open debug log", true, None::<&str>)?;
    // 9.13: ticked while the flag file is there; the log starts at the next start
    let flag_on = ccboard_core::paths::app_dir()
        .join(ccboard_core::paths::DEBUG_FLAG)
        .exists();
    let flag = CheckMenuItem::with_id(
        app,
        DEBUG_FLAG,
        "Debug log (from the next start)",
        true,
        flag_on,
        None::<&str>,
    )?;
    app.manage(FlagItem(flag.clone()));
    // Install / Update / Remove hook… (9.6c): optional, labelled for what is registered
    let hook = crate::hook_menu::item(app)?;
    let mut help_refs = refs(&help_items);
    let sep4 = line()?;
    help_refs.push(&sep4);
    help_refs.push(&data);
    help_refs.push(&log);
    help_refs.push(&flag);
    help_refs.push(&hook);
    let sep5 = line()?;
    let updates = MenuItem::with_id(app, UPDATES, "Check for updates…", true, None::<&str>)?;
    help_refs.push(&sep5);
    help_refs.push(&updates);
    let help = Submenu::with_items(app, "Help", true, &help_refs)?;

    let menu = Menu::with_items(app, &[&ccboard, &file, &edit, &view, &window, &help])?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| act(app, event.id().as_ref()));
    Ok(())
}

/// What a menu item does: the board's hash, or the data folder or the debug log opened,
/// or the debug log flag written or removed (9.13).
fn act<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let dir = ccboard_core::paths::app_dir();
    match id {
        DATA_FOLDER => open(app, &dir),
        DEBUG_LOG => {
            // this run's file (one per run since note 20), else the folder of runs
            let logs = dir.join(ccboard_core::diag::LOGS);
            if let Some(log) = ccboard_core::paths::current_debug_log() {
                open(app, log);
            } else if logs.is_dir() {
                open(app, &logs);
            } else {
                notify(
                    app,
                    "no debug log yet · Help → Debug log, then quit and open ccboard again",
                );
            }
        }
        DEBUG_FLAG => {
            let flag = dir.join(ccboard_core::paths::DEBUG_FLAG);
            let on = !flag.exists();
            let written = if on {
                std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&flag, b"on\n"))
            } else {
                std::fs::remove_file(&flag)
            };
            if let (Some(tick), Some(item)) = (
                tick_after(on, written.is_ok()),
                app.try_state::<FlagItem<R>>(),
            ) {
                let _ = item.0.set_checked(tick);
            }
            match written {
                // the log starts with the process: offer to restart now (owner's note 21)
                Ok(()) if on => ask_restart(app),
                Ok(()) => notify(app, "debug log off from the next start of ccboard"),
                Err(e) => {
                    tracing::warn!(error = %e, "menu: the debug log flag was not written");
                    notify(
                        app,
                        &format!("the debug log setting could not be saved ({e})"),
                    );
                }
            }
        }
        crate::hook_menu::ID => crate::hook_menu::act(app),
        UPDATES => {
            if let Err(e) = app.opener().open_url(RELEASES, None::<&str>) {
                tracing::warn!(error = %e, "menu: the releases page did not open");
            }
        }
        hash if hash.starts_with('#') => tray::show(app, Some(hash)),
        _ => {} // the tray's own items and the system's
    }
}

/// The debug log was just turned on: restart now, or keep it for the next start. A
/// restart is a quit (the server stopped, the run marked clean) and a fresh start.
fn ask_restart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    let asker = app.clone();
    asker
        .dialog()
        .message(RESTART_ASK)
        .title("Turn on the debug log?")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Restart now".into(),
            "Later".into(),
        ))
        .show(move |now| {
            if now {
                tracing::info!("menu: restarting for the debug log");
                app.request_restart();
            } else {
                notify(
                    &app,
                    "debug log on from the next start of ccboard · Help → Open debug log shows it",
                );
            }
        });
}

/// What the restart question says.
const RESTART_ASK: &str = "The debug log starts when ccboard starts. Restart ccboard now? \
                           The board comes back on the session it shows.";

/// The tick the Debug log item must show after a click that asked for `on`: `on` when
/// the flag file was written, else what it was before (the menu has already flipped it;
/// review SYS-11).
pub fn tick_after(on: bool, written: bool) -> Option<bool> {
    Some(if written { on } else { !on })
}

/// The `ccboard` command bundled next to the app's own executable (9.6b): Tauri puts an
/// `externalBin` in `Contents/MacOS` without its target triple.
pub fn hook_program(exe: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "ccboard.exe"
    } else {
        "ccboard"
    };
    exe.parent().unwrap_or(Path::new(".")).join(name)
}

/// The command the hook runs from this app: `<the app's folder>/ccboard hook`, quoted
/// when the path has a space.
pub fn hook_command() -> String {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("ccboard-app"));
    ccboard_core::hook_setup::command_for(&hook_program(&exe).to_string_lossy())
}

fn notify<R: Runtime>(app: &AppHandle<R>, body: &str) {
    if let Err(e) = app
        .notification()
        .builder()
        .title("ccboard")
        .body(body)
        .show()
    {
        tracing::warn!(error = %e, "notification not shown");
    }
}

fn open<R: Runtime>(app: &AppHandle<R>, path: &Path) {
    if let Err(e) = app.opener().open_path(path.to_string_lossy(), None::<&str>) {
        tracing::warn!(error = %e, "menu: opening a path failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_debug_log_switch_shows_the_tick_as_it_was() {
        // review SYS-11: the menu flips a check item itself on a click; after a failed
        // write the item stayed flipped while the notice said it was not saved
        assert_eq!(tick_after(true, true), Some(true));
        assert_eq!(tick_after(false, true), Some(false));
        assert_eq!(tick_after(true, false), Some(false), "not saved: still off");
        assert_eq!(tick_after(false, false), Some(true), "not saved: still on");
    }

    #[test]
    fn every_menu_item_sends_a_hash_the_board_accepts() {
        // app/src/shell/hash.test.ts checks that the board's grammar accepts every one of
        // these hashes; this checks that the menu sends nothing else
        let list: serde_json::Value =
            serde_json::from_str(include_str!("../../src/shell/menu-actions.json")).unwrap();
        let accepted: Vec<&str> = list["hashes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_str().unwrap())
            .collect();
        let items = items();
        assert!(items.len() >= 18);
        for (sub, label, hash) in &items {
            assert!(accepted.contains(&hash.as_str()), "{sub} → {label}: {hash}");
        }
        // and every hash in the list is used by an item (or the tray's #sessions)
        for hash in accepted {
            assert!(
                hash == "#sessions" || items.iter().any(|(_, _, h)| h == hash),
                "{hash} is not in the menu"
            );
        }
    }

    #[test]
    fn the_app_side_items_send_no_hash() {
        let items = items();
        for id in APP_SIDE {
            assert!(!id.starts_with('#'), "{id}");
            assert!(items.iter().all(|(_, _, h)| h != id), "{id}");
        }
        assert!(APP_SIDE.contains(&"menu:hook"));
    }

    #[test]
    fn the_hook_runs_the_command_next_to_the_app() {
        // Windows names the command ccboard.exe and joins it with a backslash
        let bin = if cfg!(windows) {
            "ccboard.exe"
        } else {
            "ccboard"
        };
        let exe = Path::new("/Applications/ccboard.app/Contents/MacOS/ccboard-app");
        assert_eq!(
            hook_program(exe),
            Path::new("/Applications/ccboard.app/Contents/MacOS").join(bin)
        );
        let spaced = Path::new("/Users/me/My Apps/ccboard.app/Contents/MacOS/ccboard-app");
        let next_to = Path::new("/Users/me/My Apps/ccboard.app/Contents/MacOS").join(bin);
        assert_eq!(
            ccboard_core::hook_setup::command_for(&hook_program(spaced).to_string_lossy()),
            format!("\"{}\" hook", next_to.display())
        );
        // this test binary's own folder, as the app's would be
        let me = std::env::current_exe().unwrap();
        let folder = me.parent().unwrap().to_string_lossy().into_owned();
        let command = hook_command();
        assert!(
            command.trim_start_matches('"').starts_with(&folder),
            "{command}"
        );
        assert!(
            command.ends_with(&format!("{bin} hook"))
                || command.ends_with(&format!("{bin}\" hook"))
        );
        assert!(
            ccboard_core::hook_setup::parse(&command).is_some(),
            "{command}"
        );
    }
}
