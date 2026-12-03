//! ccboard-serve: the local HTTP and WebSocket server (PLAN 4.1, step 2.3).
//!
//! It binds `127.0.0.1` only. `GET /` and the board's files are served `no-store`;
//! `GET /api/health` needs no token; `/ws` needs the token in the first frame
//! (`hello`); a browser's `Origin` must name the host the page came from; with
//! `--tailscale`, `tailscale serve` puts the server on the tailnet and every proxied
//! request must carry the visitor's Tailscale login.

pub mod access;
mod routes;
pub mod tailscale;
pub mod webhook;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::{Hub, HubConfig};
use ccboard_core::shell::Shell;

/// How to run the server.
pub struct ServeConfig {
    /// Claude Code's folder and this app's folder.
    pub dirs: Dirs,
    /// The folder a `project: null` subscription means.
    pub project: PathBuf,
    /// Archive and index the followed sessions.
    pub record: bool,
    /// Recording stays off whatever the settings say (`--no-record`).
    pub forced_off: bool,
    /// The port, 0 for a free one.
    pub port: u16,
    /// Tailscale logins allowed through `tailscale serve` (empty: any login).
    pub allow: Vec<String>,
    /// Native actions.
    pub shell: Arc<dyn Shell>,
    /// How long a new socket may take to send `hello` ([`HELLO_TIMEOUT`]; tests pass less).
    pub hello_timeout: std::time::Duration,
}

/// A socket that has not said `hello` by then is closed with 4408 (review.md B.9).
pub const HELLO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// A running server.
pub struct Running {
    /// Where it listens.
    pub addr: SocketAddr,
    /// The token clients must send in `hello`.
    pub token: String,
    /// The hub (the desktop app switches recording through it).
    pub hub: Arc<Hub>,
    info: PathBuf,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    hub_stop: Option<Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    /// The board's address, with the token for the page to take.
    pub fn url(&self) -> String {
        format!("http://{}/?token={}", self.addr, self.token)
    }

    /// Stop the server and wait for it.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(tx) = self.hub_stop.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        // only while it still names this server: another (the app and `ccboard serve`
        // side by side) may have written it since (review SYS-20)
        let mine = std::fs::read(&self.info)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .is_some_and(|v| v["pid"] == std::process::id() && v["port"] == self.addr.port());
        if mine {
            let _ = std::fs::remove_file(&self.info);
        }
    }

    /// Block until the server stops (Ctrl+C ends the process).
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Block until Ctrl+C or SIGTERM (`ccboard ps --kill`): the caller then drops what it
/// runs, so its destructors stop `tailscale serve` and remove server.json (review SYS-21).
pub fn until_stopped() -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let mut term = signal(SignalKind::terminate())?;
            tokio::select! {
                stopped = tokio::signal::ctrl_c() => stopped,
                _ = term.recv() => Ok(()),
            }
        }
        #[cfg(not(unix))]
        {
            tokio::signal::ctrl_c().await
        }
    })
}

/// A random token: 32 bytes as hex.
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the system has a random source");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Start the hub and the server on a thread of their own.
pub fn start(cfg: ServeConfig) -> anyhow::Result<Running> {
    let token = new_token();
    let hub = Hub::new(HubConfig {
        dirs: cfg.dirs.clone(),
        project: cfg.project.clone(),
        record: cfg.record,
        forced_off: cfg.forced_off,
        // the webhook lives here: the core has no network code
        shell: Arc::new(webhook::WebhookShell::new(cfg.shell.clone())),
    });
    let (hub_stop, hub_stop_rx) = channel();
    let driver = hub.clone();
    let shared = hub.clone();
    std::thread::spawn(move || driver.run(&hub_stop_rx));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind(("127.0.0.1", cfg.port)))?;
    let addr = listener.local_addr()?;
    let state = routes::AppState::new(hub, token.clone(), cfg.allow, cfg.dirs.clone())
        .with_hello_timeout(cfg.hello_timeout);
    let (stop, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let thread = std::thread::spawn(move || {
        runtime.block_on(async move {
            let app = routes::router(state);
            let service = app.into_make_service_with_connect_info::<SocketAddr>();
            let _ = axum::serve(listener, service)
                .with_graceful_shutdown(async {
                    let _ = stop_rx.await;
                })
                .await;
        });
        // open boards' socket tasks, and the blocking relays that wait on the hub for
        // them, would keep a plain drop waiting forever: the desktop app stops the server
        // on its main thread when it quits, and froze there (issues.md 1)
        runtime.shutdown_timeout(std::time::Duration::from_millis(500));
    });
    let info = cfg.dirs.app.join("server.json");
    let _ = std::fs::create_dir_all(&cfg.dirs.app);
    let _ = std::fs::write(
        &info,
        serde_json::json!({"port": addr.port(), "pid": std::process::id()}).to_string(),
    );
    Ok(Running {
        addr,
        token,
        hub: shared,
        info,
        stop: Some(stop),
        hub_stop: Some(hub_stop),
        thread: Some(thread),
    })
}

/// The port of a server running on this machine for this app folder, if one says so.
pub fn running_port(app_dir: &std::path::Path) -> Option<u16> {
    let info: serde_json::Value =
        serde_json::from_slice(&std::fs::read(app_dir.join("server.json")).ok()?).ok()?;
    let pid = info.get("pid")?.as_u64()? as u32;
    ccboard_core::follow::status::pid_alive(pid)
        .then(|| info.get("port")?.as_u64().map(|p| p as u16))
        .flatten()
}
