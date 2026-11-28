//! `ccboard init`: show the hook registration for Claude Code's `settings.json`, ask,
//! and add it on "y". This is the only time ccboard writes under Claude Code's folder.

use std::io::{BufRead, Write};

use ccboard_core::paths::claude_dir;
use ccboard_core::store::archive::write_atomic;
use serde_json::{Value, json};

use crate::hook::settings_snippet;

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
    let quoted = if exe.contains(' ') {
        format!("\"{exe}\"")
    } else {
        exe
    };
    format!("{quoted} hook")
}

/// `settings` with our hook entries added where they are missing.
pub fn merge(mut settings: Value, snippet: &Value) -> (Value, bool) {
    if !settings.is_object() {
        settings = json!({});
    }
    let mut changed = false;
    let hooks = settings
        .as_object_mut()
        .unwrap()
        .entry("hooks")
        .or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    for (event, entries) in snippet["hooks"].as_object().unwrap() {
        let list = hooks
            .as_object_mut()
            .unwrap()
            .entry(event.clone())
            .or_insert_with(|| json!([]));
        if !list.is_array() {
            *list = json!([]);
        }
        let ours = |e: &Value| {
            e.to_string().contains(" hook\"") || e.to_string().contains(" hook --carry-over")
        };
        if list.as_array().unwrap().iter().any(ours) {
            continue;
        }
        list.as_array_mut()
            .unwrap()
            .extend(entries.as_array().unwrap().iter().cloned());
        changed = true;
    }
    (settings, changed)
}

pub fn run(args: &Args) -> anyhow::Result<u8> {
    let snippet = settings_snippet(&hook_command(), args.carry_over);
    let path = claude_dir().join("settings.json");
    println!(
        "Add this to {}:\n\n{}\n",
        path.display(),
        serde_json::to_string_pretty(&snippet)?
    );
    if args.print {
        return Ok(0);
    }
    print!("Add it now? [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    if !answer.trim().eq_ignore_ascii_case("y") {
        println!("Nothing changed.");
        return Ok(0);
    }
    let current: Value = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            anyhow::anyhow!(
                "{} is not valid JSON ({e}); nothing changed",
                path.display()
            )
        })?,
        Err(_) => json!({}),
    };
    let (merged, changed) = merge(current, &snippet);
    if !changed {
        println!("The hook is already registered in {}.", path.display());
        return Ok(0);
    }
    std::fs::create_dir_all(claude_dir())?;
    write_atomic(
        &path,
        (serde_json::to_string_pretty(&merged)? + "\n").as_bytes(),
    )?;
    println!(
        "Added to {}. Start (or restart) Claude Code.",
        path.display()
    );
    Ok(0)
}
