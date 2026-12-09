//! `ccboard debug on | off | send`: the debug log without the app's menu, for an app that
//! cannot open (owner's note 20). `send` gathers the debug logs and the run marks into one
//! folder on the Desktop (zipped on macOS) to send with a report: ids, times, counts and
//! errors, never a session's content, never the archive nor anything under `~/.claude`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ccboard_core::paths::{DEBUG_FLAG, DEBUG_LOG, app_dir, now_secs};

#[derive(clap::Subcommand)]
pub enum Debug {
    /// Turn the debug log on from the next start of ccboard (the app or `serve`).
    On,
    /// Turn it off from the next start.
    Off,
    /// Gather the debug logs into a folder on the Desktop (a .zip on macOS) to send.
    Send,
}

pub fn run(what: &Debug) -> Result<u8> {
    let app = app_dir();
    let flag = app.join(DEBUG_FLAG);
    match what {
        Debug::On => {
            std::fs::create_dir_all(&app)?;
            std::fs::write(&flag, b"on\n")?;
            println!("The debug log is on from the next start of ccboard.");
        }
        Debug::Off => {
            if flag.exists() {
                std::fs::remove_file(&flag)?;
            }
            println!("The debug log is off from the next start of ccboard.");
        }
        Debug::Send => {
            let out = gather(&app, &desktop())?;
            println!("Send this to whoever asked: {}", out.display());
        }
    }
    Ok(0)
}

/// The Desktop, else the current folder.
fn desktop() -> PathBuf {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Desktop"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Copy the debug logs (whatever the retention left), the run marks and an old
/// `debug.log` into `<into>/ccboard-debug-<time>`, and zip it on macOS (the system's
/// `ditto`; no zip library). Returns what to send.
pub fn gather(app: &Path, into: &Path) -> Result<PathBuf> {
    let stamp: String = ccboard_core::store::search::iso(now_secs())
        .chars()
        .take(19)
        .map(|c| if c == ':' { '-' } else { c })
        .collect();
    let out = into.join(format!("ccboard-debug-{stamp}"));
    std::fs::create_dir_all(&out).with_context(|| format!("cannot create {}", out.display()))?;
    for folder in [ccboard_core::diag::LOGS, ccboard_core::diag::RUNS] {
        copy_files(&app.join(folder), &out.join(folder))?;
    }
    let old = app.join(DEBUG_LOG);
    if old.is_file() {
        std::fs::copy(&old, out.join(DEBUG_LOG))?;
    }
    if cfg!(target_os = "macos") {
        let zip = out.with_extension("zip");
        let zipped = std::process::Command::new("ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&out)
            .arg(&zip)
            .status()
            .is_ok_and(|s| s.success());
        if zipped {
            let _ = std::fs::remove_dir_all(&out);
            return Ok(zip);
        }
    }
    Ok(out)
}

fn copy_files(from: &Path, to: &Path) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(from) else {
        return Ok(());
    };
    std::fs::create_dir_all(to)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            std::fs::copy(&path, to.join(entry.file_name()))?;
        }
    }
    Ok(())
}
