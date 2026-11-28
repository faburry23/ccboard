//! `tailscale serve` as a child process for as long as the server runs: HTTPS on this
//! machine's tailnet name, proxied to the loopback port, with the visitor's login in a
//! header (port of the reference's `tailscale.py`).

use std::path::Path;
use std::process::{Child, Command};

/// The macOS app's command-line binary.
pub const TAILSCALE_APP: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";

/// The tailscale command: on PATH, else the macOS app's binary.
pub fn cli() -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("tailscale");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    Path::new(TAILSCALE_APP)
        .exists()
        .then(|| TAILSCALE_APP.to_string())
}

/// Foreground `tailscale serve`, proxied to our loopback port.
pub fn serve_command(cli: &str, port: u16) -> Vec<String> {
    vec![
        cli.to_string(),
        "serve".into(),
        format!("http://127.0.0.1:{port}"),
    ]
}

/// This machine's tailnet name (`Self.DNSName` without the trailing dot).
pub fn dns_name(cli: &str) -> Option<String> {
    let out = Command::new(cli).args(["status", "--json"]).output().ok()?;
    let status: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let name = status
        .get("Self")?
        .get("DNSName")?
        .as_str()?
        .trim_end_matches('.')
        .to_string();
    (!name.is_empty()).then_some(name)
}

/// The running `tailscale serve`; stopped when dropped.
pub struct Proxy {
    child: Option<Child>,
}

impl Proxy {
    /// Start `tailscale serve` for a port.
    pub fn start(cli: &str, port: u16) -> std::io::Result<Self> {
        let cmd = serve_command(cli, port);
        let child = Command::new(&cmd[0]).args(&cmd[1..]).spawn()?;
        Ok(Self { child: Some(child) })
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn serve_runs_in_the_foreground_to_our_loopback_port() {
        assert_eq!(
            super::serve_command("/x/tailscale", 8123),
            ["/x/tailscale", "serve", "http://127.0.0.1:8123"]
        );
    }
}
