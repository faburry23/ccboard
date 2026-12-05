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
    /// Write a pane: serve it from its folder (what it asks for allowed), open the board
    /// with it, and reload it whenever a file changes. Ctrl+C stops.
    Dev {
        /// The folder with manifest.json.
        folder: PathBuf,
        /// The port (default: a free one).
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Print the address instead of opening the browser.
        #[arg(long)]
        no_open: bool,
    },
}

/// The folder's files with their times and sizes, to see a change.
fn stamp(folder: &std::path::Path) -> Vec<(PathBuf, std::time::SystemTime, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') || name == "node_modules" {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if let Ok(t) = meta.modified() {
                out.push((entry.path(), t, meta.len()));
            }
        }
    }
    out.sort();
    out
}

fn dev(folder: &std::path::Path, port: u16, no_open: bool) -> anyhow::Result<u8> {
    use ccboard_serve::{ServeConfig, start};
    let folder = ccboard_core::paths::canonical(folder)?;
    let m = panes::read_manifest(&folder)?;
    let dirs = Dirs::from_env();
    // the saved Recording setting, as `ccboard serve` reads it (review SYS-18)
    let record = ccboard_core::store::settings::recording(&dirs.app);
    let running = start(ServeConfig {
        dirs,
        project: std::env::current_dir()?,
        record,
        forced_off: false,
        port,
        allow: Vec::new(),
        shell: std::sync::Arc::new(ccboard_core::shell::NoopShell),
        hello_timeout: ccboard_serve::HELLO_TIMEOUT,
    })?;
    running.hub.set_dev_pane(Some(folder.clone()));
    let url = format!("{}&pane={}", running.url(), m.id);
    println!("{url}");
    println!(
        "serving {} from {} · it reloads when a file changes · Ctrl+C stops",
        m.id,
        folder.display()
    );
    if !no_open {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = std::process::Command::new(opener).arg(&url).spawn();
    }
    // the folder is watched on a thread; Ctrl+C or SIGTERM stops it, then the server is
    // dropped, which removes server.json (review SYS-32, as `serve` since SYS-21)
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watcher = {
        let (stop, hub, id) = (stop.clone(), running.hub.clone(), m.id.clone());
        std::thread::spawn(move || {
            let mut seen = stamp(&folder);
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(400));
                let now = stamp(&folder);
                if now != seen {
                    seen = now;
                    match panes::read_manifest(&folder) {
                        Ok(_) => {
                            hub.pane_changed(&id);
                            println!("reloaded {id}");
                        }
                        Err(e) => eprintln!("{e}"),
                    }
                }
            }
        })
    };
    ccboard_serve::until_stopped()?;
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = watcher.join();
    drop(running);
    Ok(0)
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
        Panes::Dev {
            folder,
            port,
            no_open,
        } => return dev(folder, *port, *no_open),
    }
    Ok(0)
}
