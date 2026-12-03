//! `ccboard audit`: everything ccboard reads, writes, deletes, listens on and sends, with
//! the real paths on this machine: the rows of `ccboard_core::footprint`, which
//! docs/SECURITY.md is generated from (review SYS-24 = DOC-4).

use ccboard_core::footprint::{Act, ROWS, resolve};
use ccboard_core::paths::Dirs;

fn listen(d: &Dirs) -> String {
    match ccboard_serve::running_port(&d.app) {
        Some(port) => format!("127.0.0.1:{port} (in use now)"),
        None => "127.0.0.1:<random port> (no server running now)".to_string(),
    }
}

pub fn run() -> anyhow::Result<u8> {
    let d = Dirs::from_env();
    let (claude, app) = (d.claude.display().to_string(), d.app.display().to_string());
    let width = ROWS.iter().map(|r| r.act.word().len()).max().unwrap_or(0);
    for r in ROWS {
        let path = if r.act == Act::Listen && r.path.contains("127.0.0.1") {
            listen(&d)
        } else {
            resolve(r.path, &claude, &app)
        };
        // the table writes `/`; Windows writes its paths with `\`
        let path = if cfg!(windows) {
            path.replace('/', "\\")
        } else {
            path
        };
        let why = [r.when, r.what]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(": ")
            .replace('`', "");
        println!("{:<width$}  {path}\n{:<width$}  {why}", r.act.word(), "");
    }
    println!(
        "\nNothing else is read, written or sent. Never read: {claude}/.credentials*, any keychain, any *_API_KEY variable.\nNever run: claude. Git commands are read-only."
    );
    Ok(0)
}
