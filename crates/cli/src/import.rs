//! `ccboard import-ccview`: copy what the previous tool kept under
//! `<claude dir>/ccview/` (archived sessions, notes, bookmarks, saved layouts, key
//! changes) into ccboard, after asking. The originals are left as they are.

use std::io::{BufRead, Write};
use std::path::Path;

use ccboard_core::paths::{Dirs, claude_dir};
use ccboard_core::store::archive::{archived_logs, session_size};
use ccboard_core::store::db::Connection;
use ccboard_core::store::{archive_dir, db, db_path, index, layouts, notes, settings};
use serde_json::Value;

#[derive(clap::Args)]
pub struct Args {
    /// Do not ask.
    #[arg(long)]
    yes: bool,
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)?.flatten() {
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else if !to.exists() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn ask(question: &str) -> anyhow::Result<bool> {
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}

pub fn run(args: &Args) -> anyhow::Result<u8> {
    let old = claude_dir().join("ccview");
    let old_archive = old.join("archive");
    let logs = archived_logs(&old_archive);
    let size: u64 = logs
        .iter()
        .map(|l| session_size(&old_archive, &stem(l)))
        .sum();
    if logs.is_empty() && !old.join("layouts").is_dir() && !old.join("keys.json").exists() {
        println!("Nothing to import under {}.", old.display());
        return Ok(1);
    }
    let question = format!(
        "Copy {} archived sessions ({:.1} MB), notes, bookmarks, layouts and keys from {}?",
        logs.len(),
        size as f64 / 1e6,
        old.display()
    );
    if !args.yes && !ask(&question)? {
        println!("Nothing changed.");
        return Ok(0);
    }
    let dirs = Dirs::from_env();
    let archive = archive_dir(&dirs.app);
    let conn = db::open(&db_path(&dirs.app))?;
    for log in &logs {
        let id = stem(log);
        for name in [format!("{id}.jsonl"), format!("{id}.meta.json")] {
            let (from, to) = (old_archive.join(&name), archive.join(&name));
            if from.exists() && !to.exists() {
                std::fs::create_dir_all(&archive)?;
                std::fs::copy(&from, &to)?;
            }
        }
        if old_archive.join(&id).is_dir() {
            copy_tree(&old_archive.join(&id), &archive.join(&id))?;
        }
        import_notes(&conn, &old_archive, &id)?;
    }
    import_layouts(&conn, &old.join("layouts"))?;
    import_keys(&conn, &old.join("keys.json"))?;
    let indexed = index::ensure(&conn, &archive)?;
    println!(
        "Imported {} sessions ({indexed} indexed), notes, bookmarks, layouts and keys.",
        logs.len()
    );
    Ok(0)
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn import_notes(conn: &Connection, dir: &Path, id: &str) -> anyhow::Result<()> {
    if let Ok(text) = std::fs::read_to_string(dir.join(format!("{id}.notes.md")))
        && notes::notes_get(conn, id)?.is_empty()
    {
        notes::notes_set(conn, id, text.trim())?;
    }
    let Ok(bytes) = std::fs::read(dir.join(format!("{id}.marks.json"))) else {
        return Ok(());
    };
    let marks: Vec<Value> = serde_json::from_slice(&bytes).unwrap_or_default();
    let known: Vec<(i64, Option<i64>)> = notes::marks(conn, id)?
        .iter()
        .map(|m| (m.turn, m.line))
        .collect();
    for m in marks {
        let Some(turn) = m.get("turn").and_then(Value::as_i64) else {
            continue;
        };
        let line = m.get("line").and_then(Value::as_i64);
        if !known.contains(&(turn, line)) {
            notes::toggle_mark(
                conn,
                id,
                turn,
                line,
                m.get("label").and_then(Value::as_str).unwrap_or(""),
            )?;
        }
    }
    Ok(())
}

fn import_layouts(conn: &Connection, dir: &Path) -> anyhow::Result<()> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for path in entries.flatten().map(|e| e.path()) {
        let name = stem(&path);
        // saved layouts are <name>.json; <time>-<pid>.json files were run state
        let run_state = name.split('-').count() == 2
            && name
                .split('-')
                .all(|p| p.chars().all(|c| c.is_ascii_digit()));
        if path.extension().is_none_or(|e| e != "json")
            || run_state
            || layouts::get(conn, &name)?.is_some()
        {
            continue;
        }
        if let Ok(tree) = serde_json::from_slice::<Value>(&std::fs::read(&path)?) {
            layouts::put(conn, &name, &tree)?;
        }
    }
    Ok(())
}

fn import_keys(conn: &Connection, path: &Path) -> anyhow::Result<()> {
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(());
    };
    let Ok(keys @ Value::Object(_)) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(());
    };
    if settings::get_all(conn)?.contains_key("keys") {
        return Ok(());
    }
    settings::put(conn, &[("keys".to_string(), keys)].into())?;
    Ok(())
}
