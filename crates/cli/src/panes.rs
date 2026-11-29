//! `ccboard panes`: install, list and remove user panes (step 8.1). Installing copies the
//! folder into the app folder; what the pane asks for (the database, network origins) is
//! asked here, once, and only what you accept is allowed.

use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;

use ccboard_core::panes::{self, Accepted};
use ccboard_core::paths::Dirs;

#[derive(clap::Subcommand)]
pub enum Panes {
    /// Copy a pane's folder into ccboard (replaces an earlier install of the same id).
    Install {
        /// The folder with manifest.json.
        folder: PathBuf,
        /// Accept what the pane asks for without asking.
        #[arg(long)]
        yes: bool,
    },
    /// The installed panes.
    List,
    /// Remove an installed pane.
    Remove {
        /// Its id.
        id: String,
    },
}

fn ask(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    matches!(line.trim(), "y" | "Y" | "yes")
}

pub fn run(cmd: &Panes) -> anyhow::Result<u8> {
    let app = Dirs::from_env().app;
    match cmd {
        Panes::Install { folder, yes } => {
            let m = panes::read_manifest(folder)?;
            let interactive = std::io::stdin().is_terminal();
            let mut accepted = Accepted::default();
            if m.permissions.query {
                accepted.query = *yes
                    || (interactive
                        && ask(&format!(
                            "{} asks to read your sessions' database (read-only SQL). Allow?",
                            m.id
                        )));
            }
            for origin in &m.permissions.network {
                if *yes
                    || (interactive
                        && ask(&format!("{} asks to fetch from {origin}. Allow?", m.id)))
                {
                    accepted.network.push(origin.clone());
                }
            }
            let asked = m.permissions.query || !m.permissions.network.is_empty();
            if asked && !interactive && !yes {
                eprintln!("not a terminal: nothing the pane asked for is allowed (use --yes)");
            }
            let done = panes::install(&app, folder, &accepted)?;
            println!(
                "installed {} {} ({}) · database: {} · network: {}",
                done.manifest.id,
                done.manifest.version,
                done.manifest.title,
                if done.accepted.query { "yes" } else { "no" },
                if done.accepted.network.is_empty() {
                    "none".to_string()
                } else {
                    done.accepted.network.join(", ")
                }
            );
            println!(
                "add it to the board with Ctrl+p → Change pane to… → {}",
                done.manifest.title
            );
        }
        Panes::List => {
            let all = panes::list(&app);
            if all.is_empty() {
                println!("no user panes installed");
            }
            for p in all {
                println!(
                    "{}\t{}\t{}\tdatabase: {}\tnetwork: {}",
                    p.manifest.id,
                    p.manifest.version,
                    p.manifest.title,
                    if p.accepted.query { "yes" } else { "no" },
                    if p.accepted.network.is_empty() {
                        "none".to_string()
                    } else {
                        p.accepted.network.join(",")
                    }
                );
            }
        }
        Panes::Remove { id } => {
            panes::remove(&app, id)?;
            println!("removed {id}");
        }
    }
    Ok(0)
}
