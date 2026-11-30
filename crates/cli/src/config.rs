//! `ccboard config export <file>` and `ccboard config import <file>` (phase 9.5b): the
//! settings and saved layouts as one JSON file. Import shows what will change and asks
//! (`--yes` skips the question). Only the file you name is read or written.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use ccboard_core::paths::Dirs;
use ccboard_core::store::{config, db, db_path};

#[derive(clap::Subcommand)]
pub enum Config {
    /// Write the settings and saved layouts to a file.
    Export {
        /// Where to write.
        file: PathBuf,
    },
    /// Merge a file written by `config export`: settings key by key, layouts by name.
    Import {
        /// The file to read.
        file: PathBuf,
        /// Do not ask.
        #[arg(long)]
        yes: bool,
    },
}

pub fn run(c: &Config) -> anyhow::Result<u8> {
    let dirs = Dirs::from_env();
    std::fs::create_dir_all(&dirs.app)?;
    let conn = db::open(&db_path(&dirs.app))?;
    match c {
        Config::Export { file } => {
            let value = config::export(&conn)?;
            let n = |k: &str| value[k].as_object().map_or(0, serde_json::Map::len);
            std::fs::write(file, serde_json::to_string_pretty(&value)? + "\n")?;
            println!(
                "Wrote {} settings and {} layouts to {}",
                n("settings"),
                n("layouts"),
                file.display()
            );
            Ok(0)
        }
        Config::Import { file, yes } => {
            let value: serde_json::Value = serde_json::from_slice(&std::fs::read(file)?)?;
            let plan = config::plan(&conn, &value).map_err(anyhow::Error::msg)?;
            if plan.is_empty() {
                println!("Nothing to change: these settings and layouts are already here.");
                return Ok(0);
            }
            for (k, now, new) in &plan.settings {
                let now = now
                    .as_ref()
                    .map_or("(unset)".to_string(), ToString::to_string);
                println!("  setting {k}: {now} -> {new}");
            }
            for (name, replaced) in &plan.layouts {
                let what = if *replaced { "replaced" } else { "added" };
                println!("  layout {name}: {what}");
            }
            if !yes && !ask("Import these?")? {
                println!("Nothing changed.");
                return Ok(1);
            }
            let done = config::import(&conn, &value).map_err(anyhow::Error::msg)?;
            println!(
                "Imported {} settings and {} layouts.",
                done.settings.len(),
                done.layouts.len()
            );
            Ok(0)
        }
    }
}

fn ask(question: &str) -> anyhow::Result<bool> {
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}
