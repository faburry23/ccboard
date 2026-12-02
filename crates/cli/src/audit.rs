//! `ccboard audit`: everything ccboard reads, writes and listens on (PLAN section 11),
//! with the real paths on this machine.

use ccboard_core::paths::Dirs;
use ccboard_core::store::{archive_dir, db_path};

fn listen(d: &Dirs) -> String {
    match ccboard_serve::running_port(&d.app) {
        Some(port) => format!("127.0.0.1:{port} (in use now)"),
        None => "127.0.0.1:<random port> (no server running now)".to_string(),
    }
}

pub fn run() -> anyhow::Result<u8> {
    let d = Dirs::from_env();
    let (claude, app) = (d.claude.display(), d.app.display());
    let rows = [
        (
            "read",
            format!("{claude}/projects/<project>/<session>.jsonl"),
            "session logs",
        ),
        (
            "read",
            format!("{claude}/projects/<project>/<session>/tool-results/*.txt"),
            "spilled tool outputs",
        ),
        (
            "read",
            format!("{claude}/sessions/<pid>.json"),
            "live status",
        ),
        (
            "read",
            "<the session's project folder>".to_string(),
            "file list and one file's text, only while a files pane asks (512 KB, inside only)",
        ),
        (
            "read",
            "<a background task's output file, named in the log>".to_string(),
            "its last 40 lines, only while the task is open in the tasks pane",
        ),
        (
            "write once",
            format!("{claude}/settings.json"),
            "hook registration, only by `ccboard init` after you say y",
        ),
        (
            "write",
            db_path(&d.app).display().to_string(),
            "the database",
        ),
        (
            "write",
            format!(
                "{}/<session>.jsonl and <session>/",
                archive_dir(&d.app).display()
            ),
            "copies of the logs",
        ),
        (
            "write",
            format!("{app}/sessions/<session>.json"),
            "pointer files (the hook)",
        ),
        ("write", format!("{app}/wake"), "wake file (the hook)"),
        (
            "write",
            format!("{app}/debug.log"),
            "only when CCBOARD_DEBUG=1 or the app's Help → Debug log is ticked",
        ),
        (
            "write",
            format!("{app}/debug-log.on"),
            "the app's Help → Debug log (removed when unticked)",
        ),
        (
            "listen",
            listen(&d),
            "the local server, while the app or `ccboard serve` runs",
        ),
    ];
    let width = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
    for (what, path, why) in rows {
        println!("{what:<width$}  {path}\n{:<width$}  {why}", "");
    }
    println!(
        "\nNothing else is read or written. Never read: {claude}/.credentials*, any keychain, any *_API_KEY variable.\nNever run: claude. Git commands are read-only."
    );
    Ok(0)
}
