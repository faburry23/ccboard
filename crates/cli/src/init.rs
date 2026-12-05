//! `ccboard init`: show the hook registration for Claude Code's `settings.json`, ask,
//! and add it on "y". This is the only time ccboard writes under Claude Code's folder.

use std::io::{BufRead, Write};

use ccboard_core::hook_setup;
use ccboard_core::paths::claude_dir;
use ccboard_core::store::archive::write_atomic_synced;
use serde_json::{Value, json};

#[derive(clap::Args)]
pub struct Args {
    /// Also register the opt-in `--carry-over` on SessionStart.
    #[arg(long)]
    carry_over: bool,
    /// Only print the snippet; do not ask.
    #[arg(long)]
    print: bool,
}

/// The command hooks run: this program's absolute path (hooks may not have your PATH).
fn hook_command() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "ccboard".into());
    hook_setup::command_for(&exe)
}

pub fn run(args: &Args) -> anyhow::Result<u8> {
    let snippet = hook_setup::snippet(&hook_command(), args.carry_over);
    let path = claude_dir().join("settings.json");
    println!(
        "Add this to {}:\n\n{}\n",
        path.display(),
        serde_json::to_string_pretty(&snippet)?
    );
    if args.print {
        return Ok(0);
    }
    // read before asking, so an install missing an event is asked about by name; an
    // error is reported after the answer, as before, and leaves the file alone
    let current = read_settings(&path);
    let missing = current
        .as_ref()
        .ok()
        .and_then(hook_setup::registered)
        .map(|h| h.missing)
        .unwrap_or_default();
    if missing.is_empty() {
        print!("Add it now? [y/N] ");
    } else {
        print!(
            "The hook is registered, but without {}: add it? [y/N] ",
            missing.join(", ")
        );
    }
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    if !answer.trim().eq_ignore_ascii_case("y") {
        println!("Nothing changed.");
        return Ok(0);
    }
    let current = current?;
    // ours under another path (a moved binary) or without the carry-over asked for is
    // replaced, as the app's Update hook… does (review SYS-10)
    let wanted = hook_setup::parse(&hook_command()).map(|h| hook_setup::Hook {
        carry_over: args.carry_over,
        ..h
    });
    let before = hook_setup::registered(&current);
    if before.is_some() && before == wanted {
        println!("The hook is already registered in {}.", path.display());
        return Ok(0);
    }
    let updating = before.is_some();
    let (without, _) = hook_setup::remove(current);
    let (merged, _) = hook_setup::merge(without, &snippet);
    std::fs::create_dir_all(claude_dir())?;
    write_atomic_synced(
        &path,
        (serde_json::to_string_pretty(&merged)? + "\n").as_bytes(),
    )?;
    let done = if updating {
        "The hook is updated in"
    } else {
        "Added to"
    };
    println!("{done} {}. Start (or restart) Claude Code.", path.display());
    Ok(0)
}

/// Claude Code's settings file: an empty object when there is none; an error when it
/// cannot be read or is not JSON (then nothing is written).
fn read_settings(path: &std::path::Path) -> anyhow::Result<Value> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            anyhow::anyhow!(
                "{} is not valid JSON ({e}); nothing changed",
                path.display()
            )
        }),
        // only a missing file is an empty one: any other error leaves the file alone
        // (review SYS-4 = FOL-5)
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => anyhow::bail!(
            "{} could not be read ({e}); nothing changed",
            path.display()
        ),
    }
}
