//! Help → Install / Update / Remove hook… (PLAN 9.6c). Useful, never necessary: the app
//! works without the hook, and a user who never opens this item never hears of it. The
//! registration is written to Claude Code's own `settings.json` only after the user said
//! yes, atomically, as `ccboard init` does. The one other word about it: at start, when
//! our hook points to a program that is gone (the app moved), one notification.

use std::path::{Path, PathBuf};

use ccboard_core::hook_setup::{self, Hook};
use ccboard_core::paths::claude_dir;
use ccboard_core::store::archive::write_atomic;
use serde_json::{Value, json};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_notification::NotificationExt;

use crate::menu::{hook_command, hook_program};

/// The menu item's id (an app-side item: no hash).
pub const ID: &str = "menu:hook";

/// Where the hook stands, as read from the settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// None of ours is registered.
    Missing,
    /// Ours is registered under another program (an older build, a moved app).
    Elsewhere,
    /// Ours is registered under this app's own `ccboard`.
    Here,
}

/// The state for what is registered and this app's program.
pub fn state(registered: Option<&Hook>, program: &Path) -> State {
    match registered {
        None => State::Missing,
        Some(h) if Path::new(&h.command) == program => State::Here,
        Some(_) => State::Elsewhere,
    }
}

/// The item's label for a state.
pub fn label(state: State) -> &'static str {
    match state {
        State::Missing => "Install hook…",
        State::Elsewhere => "Update hook…",
        State::Here => "Remove hook…",
    }
}

/// The registered program is gone (the app was moved or deleted).
pub fn moved(registered: &Hook) -> bool {
    !Path::new(&registered.command).exists()
}

fn settings_path() -> PathBuf {
    claude_dir().join("settings.json")
}

/// The settings file now: an empty object when there is none, an error when it cannot be
/// read or is not JSON (then nothing is written).
fn read() -> Result<Value, String> {
    let path = settings_path();
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            format!(
                "{} is not valid JSON ({e}); nothing changed",
                path.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("{} could not be read ({e})", path.display())),
    }
}

fn write(settings: &Value) -> Result<(), String> {
    let path = settings_path();
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())? + "\n";
    std::fs::create_dir_all(claude_dir()).map_err(|e| e.to_string())?;
    write_atomic(&path, text.as_bytes())
        .map_err(|e| format!("{} could not be written ({e})", path.display()))
}

/// This app's own `ccboard`, the program the hook runs.
fn program() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("ccboard-app"));
    hook_program(&exe)
}

/// Why Install or Update hook… must not write `program` for the app running at `exe`, if
/// it must not: macOS runs a downloaded app that was not moved from a temporary copy
/// (App Translocation) whose path is gone after it quits (review SYS-6), or the build has
/// no bundled `ccboard` (a release built without the sidecar, `make dev` before the
/// command was built; review SYS-2). Nothing is written then.
pub fn refusal(program: &Path, exe: &Path) -> Option<&'static str> {
    if exe.to_string_lossy().contains("/AppTranslocation/") {
        return Some(
            "Move ccboard to Applications first, open it from there, then install the hook",
        );
    }
    if !program.exists() {
        return Some("This build has no ccboard command; use `ccboard init` from a terminal");
    }
    None
}

fn current() -> State {
    let registered = read().ok().and_then(|v| hook_setup::registered(&v));
    state(registered.as_ref(), &program())
}

/// The item, kept to change its label after a change.
struct Item<R: Runtime>(MenuItem<R>);

/// The menu item, labelled for the state read now.
pub fn item<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<MenuItem<R>> {
    let item = MenuItem::with_id(app, ID, label(current()), true, None::<&str>)?;
    app.manage(Item(item.clone()));
    Ok(item)
}

fn refresh<R: Runtime>(app: &AppHandle<R>) {
    if let Some(item) = app.try_state::<Item<R>>()
        && let Err(e) = item.0.set_text(label(current()))
    {
        tracing::warn!(error = %e, "hook menu: label not changed");
    }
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

/// What the user said yes to.
#[derive(Debug, Clone, Copy)]
enum Change {
    Install { carry_over: bool, updating: bool },
    Remove,
}

/// Read, change and write the settings file; the notification's text.
fn apply(change: Change) -> Result<&'static str, String> {
    let settings = read()?;
    let (without, _) = hook_setup::remove(settings);
    let next = match change {
        Change::Remove => without,
        Change::Install { carry_over, .. } => {
            let command = hook_command();
            hook_setup::merge(without, &hook_setup::snippet(&command, carry_over)).0
        }
    };
    write(&next)?;
    Ok(match change {
        Change::Remove => "ccboard's hook is removed",
        Change::Install { updating: true, .. } => "ccboard's hook is updated",
        Change::Install { .. } => "ccboard's hook is installed",
    })
}

/// The file work, off the main thread (as `save_file` does); then the label follows.
fn finish<R: Runtime>(app: AppHandle<R>, change: Change) {
    std::thread::spawn(move || {
        match apply(change) {
            Ok(done) => notify(&app, done),
            Err(e) => notify(&app, &e),
        }
        refresh(&app);
    });
}

/// The item was clicked: ask (twice to install), then change the file.
pub fn act<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    match current() {
        State::Here => {
            let asker = app.clone();
            asker
                .dialog()
                .message("Remove ccboard's hook from Claude Code's settings?")
                .title("Remove ccboard's hook?")
                .buttons(MessageDialogButtons::YesNo)
                .show(move |yes| {
                    if yes {
                        finish(app, Change::Remove);
                    }
                });
        }
        found => {
            let exe = std::env::current_exe().unwrap_or_default();
            if let Some(why) = refusal(&program(), &exe) {
                notify(&app, why);
                return;
            }
            let updating = found == State::Elsewhere;
            let command = hook_command();
            let first = app.clone();
            first
                .dialog()
                .message(format!(
                    "Claude Code will run {command} when a session starts, when it \
                     notifies and when it stops. It tells ccboard which session is \
                     live. Nothing is sent to Claude."
                ))
                .title(if updating {
                    "Update ccboard's hook?"
                } else {
                    "Install ccboard's hook?"
                })
                .buttons(MessageDialogButtons::YesNo)
                .show(move |yes| {
                    if !yes {
                        return;
                    }
                    let second = app.clone();
                    second
                        .dialog()
                        .message(
                            "Also carry open to-dos into a new session? That text is the \
                             one thing ccboard hands to Claude.",
                        )
                        .title("Carry to-dos over?")
                        .buttons(MessageDialogButtons::YesNo)
                        .show(move |carry_over| {
                            finish(
                                app,
                                Change::Install {
                                    carry_over,
                                    updating,
                                },
                            );
                        });
                });
        }
    }
}

/// At start, once: our hook points to a program that is gone. Never anything else.
pub fn check_moved<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let registered = read().ok().and_then(|v| hook_setup::registered(&v));
        if registered.as_ref().is_some_and(moved) {
            notify(
                &app,
                "ccboard's hook points to a moved app · Help → Update hook…",
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "/Applications/ccboard.app/Contents/MacOS/ccboard";

    fn hook(command: &str) -> Hook {
        Hook {
            command: command.into(),
            carry_over: false,
        }
    }

    #[test]
    fn the_label_follows_what_is_registered() {
        let here = Path::new(HERE);
        assert_eq!(label(state(None, here)), "Install hook…");
        let old = hook("/Users/me/old/ccboard");
        assert_eq!(label(state(Some(&old), here)), "Update hook…");
        assert_eq!(label(state(Some(&hook(HERE)), here)), "Remove hook…");
    }

    #[test]
    fn install_is_refused_without_the_command_or_from_a_translocated_app() {
        // review SYS-2 = DOC-2: a release build had no bundled `ccboard`, and Install
        // hook… registered the missing program; SYS-6: an app macOS runs from
        // AppTranslocation registered a path that is gone after it quits
        let dir = std::env::temp_dir().join(format!("ccboard-hook-refuse-{}", std::process::id()));
        let app = dir.join("ccboard.app/Contents/MacOS");
        std::fs::create_dir_all(&app).unwrap();
        let exe = app.join("ccboard-app");
        let program = app.join("ccboard");
        assert!(refusal(&program, &exe).is_some(), "no bundled ccboard");
        std::fs::write(&program, b"").unwrap();
        assert_eq!(refusal(&program, &exe), None, "a normal app installs");
        let moved = Path::new(
            "/private/var/folders/x/T/AppTranslocation/0A1B/d/ccboard.app/Contents/MacOS",
        );
        assert!(
            refusal(&program, &moved.join("ccboard-app")).is_some(),
            "a translocated app"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn moved_when_the_program_is_gone() {
        let dir = std::env::temp_dir().join(format!("ccboard-hook-menu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let there = dir.join("ccboard");
        std::fs::write(&there, b"").unwrap();
        assert!(!moved(&hook(&there.to_string_lossy())));
        assert!(moved(&hook(
            &dir.join("gone").join("ccboard").to_string_lossy()
        )));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
