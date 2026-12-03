//! `ccboard serve`: the board in a browser tab, on this machine or, with `--tailscale`,
//! on your own devices through `tailscale serve`.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use ccboard_core::paths::Dirs;
use ccboard_core::shell::NoopShell;
use ccboard_serve::tailscale::{Proxy, cli, dns_name};
use ccboard_serve::{ServeConfig, start};

#[derive(clap::Args)]
pub struct Args {
    /// The port (default: a free one).
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Also serve on your tailnet with `tailscale serve` (HTTPS, your Tailscale login).
    #[arg(long)]
    tailscale: bool,
    /// Only this Tailscale login may connect (repeatable).
    #[arg(long, value_name = "LOGIN")]
    allow: Vec<String>,
    /// The project folder a board follows by default (default: the current folder).
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
    /// Do not archive or index the sessions followed.
    #[arg(long)]
    no_record: bool,
}

pub fn run(a: &Args) -> anyhow::Result<u8> {
    let project = match &a.project {
        Some(p) => p.clone(),
        None => std::env::current_dir()?,
    };
    let dirs = Dirs::from_env();
    warn_rules(&dirs);
    // the saved setting, unless --no-record (3.6)
    let record = !a.no_record && ccboard_core::store::settings::recording(&dirs.app);
    let cfg = ServeConfig {
        dirs,
        project,
        record,
        forced_off: a.no_record,
        port: a.port,
        allow: a.allow.clone(),
        shell: Arc::new(NoopShell),
        hello_timeout: ccboard_serve::HELLO_TIMEOUT,
    };
    let running = start(cfg).context("could not start the server")?;
    println!("{}", running.url());
    let proxy = if a.tailscale {
        let cli = cli().context("tailscale is not installed (https://tailscale.com/download)")?;
        let name = dns_name(&cli).context("tailscale has no tailnet name: is it logged in?")?;
        let proxy = Proxy::start(&cli, running.addr.port())?;
        println!("https://{name}/?token={}", running.token);
        Some(proxy)
    } else {
        None
    };
    // on Ctrl+C or SIGTERM: the proxy first (its route goes), then the server (its
    // server.json goes); before, a signal ended the process with neither (review SYS-21)
    ccboard_serve::until_stopped().context("could not wait for a stop signal")?;
    drop(proxy);
    drop(running);
    Ok(0)
}

/// A rules file that cannot be used: say so on stderr (the errors pane says it too); the
/// built-in rules still run (step 6.1).
pub fn warn_rules(dirs: &Dirs) {
    let path = dirs.app.join(ccboard_core::watch::rules::FILE);
    if let Some(error) = ccboard_core::watch::rules::load(&path).error {
        eprintln!(
            "warning: {error} ({}); your own rules are off",
            path.display()
        );
    }
}
