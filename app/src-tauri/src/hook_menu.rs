//! Help → Install / Update / Remove hook… (PLAN 9.6c). Useful, never necessary: the app
//! works without the hook, and a user who never opens this item never hears of it. The
//! registration is written to Claude Code's own `settings.json` only after the user said
//! yes, atomically, as `ccboard init` does. The one other word about it: at start, when
//! our hook points to a program that is gone (the app moved) or lacks an event added since
//! it was installed, one notification.

use std::path::{Path, PathBuf};

use ccboard_core::hook_setup::{self, Hook};
use ccboard_core::paths::claude_dir;
use ccboard_core::store::archive::write_atomic_synced;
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
    /// Ours is registered under another program (an older build, a moved app), or without
    /// one of the events (an install from before it was added).
    Elsewhere,
    /// Ours is registered under this app's own `ccboard`.
    Here,
}

/// The state for what is registered and this app's program.
pub fn state(registered: Option<&Hook>, program: &Path) -> State {
    match registered {
        None => State::Missing,
        Some(h) if Path::new(&h.command) == program && h.missing.is_empty() => State::Here,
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

/// The registered program is gone (the app was moved or deleted). Only a full path can
/// be checked: a bare name (`ccboard hook`, PLAN 7.8) is looked up on PATH by Claude Code,
/// not in the app's working folder (review SYS-9).
pub fn moved(registered: &Hook) -> bool {
    let program = Path::new(&registered.command);
    program.is_absolute() && !program.exists()
}

fn settings_path() -> PathBuf {
    claude_dir().join("settings.json")
}

/// The settings file now: an empty object when there is none, an error when it cannot be
/// read or is not JSON (then nothing is written).
fn read() -> Result<Value, String> {
    read_at(&settings_path())
}

fn read_at(path: &Path) -> Result<Value, String> {
    match std::fs::read(path) {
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

fn write_at(path: &Path, settings: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())? + "\n";
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    write_atomic_synced(path, text.as_bytes())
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

/// The warning before installing from an app that is not under `/Applications` or
/// `~/Applications` (owner's note 9): a build folder or Downloads can change or go, and
/// then Claude Code runs a missing program on every hook event (review SYS-2). The owner
/// may want a dev build's hook on purpose, so it asks; it does not refuse.
pub fn outside_applications(exe: &Path, home: &Path) -> Option<&'static str> {
    let inside = exe.starts_with("/Applications") || exe.starts_with(home.join("Applications"));
    (!inside).then_some(
        "ccboard is not in Applications: the hook would point into a folder that can change \
         or go (a build folder, Downloads), and then stop working. Move ccboard to \
         Applications first, or install anyway.",
    )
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

/// Read, change and write the settings file at `path`, registering `command`; the
/// notification's text (review SYS-8: the path and the command are given, for tests).
fn apply(path: &Path, command: &str, change: Change) -> Result<&'static str, String> {
    let settings = read_at(path)?;
    let (without, _) = hook_setup::remove(settings);
    let next = match change {
        Change::Remove => without,
        Change::Install { carry_over, .. } => {
            hook_setup::merge(without, &hook_setup::snippet(command, carry_over)).0
        }
    };
    write_at(path, &next)?;
    Ok(match change {
        Change::Remove => "ccboard's hook is removed",
        Change::Install { updating: true, .. } => "ccboard's hook is updated",
        Change::Install { .. } => "ccboard's hook is installed",
    })
}

/// The file work, off the main thread (as `save_file` does); then the label follows.
fn finish<R: Runtime>(app: AppHandle<R>, change: Change) {
    std::thread::spawn(move || {
        match apply(&settings_path(), &hook_command(), change) {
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
            let home = std::env::home_dir().unwrap_or_default();
            match outside_applications(&exe, &home).filter(|_| cfg!(target_os = "macos")) {
                Some(why) => {
                    let asker = app.clone();
                    asker
                        .dialog()
                        .message(why)
                        .title("ccboard is not in Applications")
                        .buttons(MessageDialogButtons::OkCancelCustom(
                            "Install anyway".into(),
                            "Cancel".into(),
                        ))
                        .show(move |anyway| {
                            if anyway {
                                ask_install(app, updating);
                            }
                        });
                }
                None => ask_install(app, updating),
            }
        }
    }
}

/// Install or Update hook…'s two questions (what Claude Code will run; carry to-dos
/// over?), then the change.
fn ask_install<R: Runtime>(app: AppHandle<R>, updating: bool) {
    let command = hook_command();
    let first = app.clone();
    first
        .dialog()
        .message(format!(
            "Claude Code will run {command} when a session starts, when it \
                     notifies, when it stops and when it ends. It tells ccboard which \
                     session is live. Nothing is sent to Claude."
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

/// The start-up notice for what is registered, if one is due: the program is gone, or an
/// event has none of ours. At most one; the moved app comes first.
pub fn notice(registered: &Hook) -> Option<&'static str> {
    if moved(registered) {
        Some("ccboard's hook points to a moved app · Help → Update hook…")
    } else if !registered.missing.is_empty() {
        Some("ccboard's hook needs an update · Help → Update hook…")
    } else {
        None
    }
}

/// At start, once: our hook points to a program that is gone, or misses an event. Never
/// anything else.
pub fn check_moved<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let registered = read().ok().and_then(|v| hook_setup::registered(&v));
        // for the debug log's header (owner's note 20): where the hook points, what it lacks
        tracing::info!(
            hook = label(state(registered.as_ref(), &program())),
            missing = ?registered.as_ref().map(|h| h.missing.clone()),
            "the hook at start"
        );
        if let Some(text) = registered.as_ref().and_then(notice) {
            notify(&app, text);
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
            missing: Vec::new(),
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
    fn an_install_without_session_end_is_offered_update_hook() {
        // follow plan FLW-1: an install from before SessionEnd was registered
        let mut settings = hook_setup::snippet(&hook_setup::command_for(HERE), false);
        settings["hooks"]
            .as_object_mut()
            .unwrap()
            .shift_remove("SessionEnd");
        let registered = hook_setup::registered(&settings).unwrap();
        assert_eq!(registered.missing, ["SessionEnd"]);
        assert_eq!(
            label(state(Some(&registered), Path::new(HERE))),
            "Update hook…"
        );
        // the start-up notice: the update, unless the app moved, which comes first
        let dir = temp("notice");
        let there = dir.join("ccboard");
        std::fs::write(&there, b"").unwrap();
        let here = Hook {
            command: there.to_string_lossy().into_owned(),
            ..registered.clone()
        };
        assert_eq!(
            notice(&here),
            Some("ccboard's hook needs an update · Help → Update hook…")
        );
        let gone = Hook {
            command: dir.join("gone/ccboard").to_string_lossy().into_owned(),
            ..registered
        };
        assert_eq!(
            notice(&gone),
            Some("ccboard's hook points to a moved app · Help → Update hook…")
        );
        let complete = Hook {
            missing: Vec::new(),
            ..here
        };
        assert_eq!(notice(&complete), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn update_adds_session_end_to_an_old_install() {
        let dir = temp("apply-session-end");
        let path = dir.join("settings.json");
        let command = hook_setup::command_for(HERE);
        let mut old = hook_setup::snippet(&command, false);
        old["hooks"]
            .as_object_mut()
            .unwrap()
            .shift_remove("SessionEnd");
        old["hooks"]["Stop"]
            .as_array_mut()
            .unwrap()
            .push(json!({"hooks": [{"type": "command", "command": "say done"}]}));
        std::fs::write(&path, old.to_string()).unwrap();
        let update = Change::Install {
            carry_over: false,
            updating: true,
        };
        assert_eq!(
            apply(&path, &command, update),
            Ok("ccboard's hook is updated")
        );
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(hook_setup::registered(&v).map(|h| h.missing), Some(vec![]));
        assert!(v["hooks"]["Stop"].to_string().contains("say done"));
        std::fs::remove_dir_all(&dir).unwrap();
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
    fn an_app_outside_applications_is_warned_about_before_installing() {
        // owner's note 9: the app run from the build folder installed the hook without a
        // word, and the next `make build` or `cargo clean` takes that program away
        let home = Path::new("/Users/me");
        let built = Path::new(
            "/Users/me/dev/target/release/bundle/macos/ccboard.app/Contents/MacOS/ccboard-app",
        );
        assert!(
            outside_applications(built, home).is_some_and(|w| w.contains("Applications")),
            "a build folder"
        );
        for exe in [
            "/Applications/ccboard.app/Contents/MacOS/ccboard-app",
            "/Users/me/Applications/ccboard.app/Contents/MacOS/ccboard-app",
        ] {
            assert_eq!(outside_applications(Path::new(exe), home), None, "{exe}");
        }
        // another user's Applications, or a name that only starts the same: outside
        for exe in [
            "/Users/you/Applications/ccboard.app/Contents/MacOS/ccboard-app",
            "/ApplicationsOld/ccboard.app/Contents/MacOS/ccboard-app",
        ] {
            assert!(
                outside_applications(Path::new(exe), home).is_some(),
                "{exe}"
            );
        }
    }

    /// A temp folder for one test, removed at the end.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ccboard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const INSTALL: Change = Change::Install {
        carry_over: false,
        updating: false,
    };

    #[test]
    fn install_writes_a_missing_file_and_remove_takes_only_ours_out() {
        // review SYS-8: apply had never run in a test
        let dir = temp("apply-missing");
        let path = dir.join(".claude/settings.json");
        assert_eq!(
            apply(&path, &hook_setup::command_for(HERE), INSTALL),
            Ok("ccboard's hook is installed")
        );
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            hook_setup::registered(&v).map(|h| h.command),
            Some(HERE.into())
        );
        assert_eq!(
            apply(&path, &hook_setup::command_for(HERE), Change::Remove),
            Ok("ccboard's hook is removed")
        );
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert!(hook_setup::registered(&v).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn update_replaces_our_old_path_and_keeps_the_users_hooks() {
        let dir = temp("apply-foreign");
        let path = dir.join("settings.json");
        let theirs = json!({"type": "command", "command": "/usr/local/bin/notify-me"});
        let start = json!({"model": "opus", "hooks": {"Stop": [{"hooks": [theirs.clone()]}]}});
        std::fs::write(&path, start.to_string()).unwrap();
        apply(
            &path,
            &hook_setup::command_for("/Users/me/old/ccboard"),
            INSTALL,
        )
        .unwrap();
        let update = Change::Install {
            carry_over: false,
            updating: true,
        };
        assert_eq!(
            apply(&path, &hook_setup::command_for(HERE), update),
            Ok("ccboard's hook is updated")
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["model"], "opus", "other settings stay");
        assert!(
            text.contains("/usr/local/bin/notify-me"),
            "the user's hook stays"
        );
        assert!(
            !text.contains("/Users/me/old/ccboard"),
            "our old path is gone"
        );
        assert_eq!(
            hook_setup::registered(&v).map(|h| h.command),
            Some(HERE.into())
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_json_is_left_as_it_is() {
        let dir = temp("apply-invalid");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let err = apply(&path, &hook_setup::command_for(HERE), INSTALL).unwrap_err();
        assert!(err.contains("is not valid JSON"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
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
        // review SYS-9: a bare `ccboard hook` (PLAN 7.8's snippet) is found on PATH by
        // Claude Code; tested relative to the app's working folder it was always "moved"
        assert!(!moved(&hook("ccboard")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
