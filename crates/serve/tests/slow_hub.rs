//! A hub busy for a long time (here: a `git` that hangs) never stalls the server's async
//! workers (review PRO-6 = SYS-5). Its own test binary: it puts a fake `git` first on
//! PATH, which no other test may see.

#![cfg(unix)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ccboard_core::follow::locator::encode_project;
use ccboard_core::paths::Dirs;
use ccboard_core::shell::NoopShell;
use ccboard_serve::{ServeConfig, start};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// Opens the fake git's gate when the test ends, pass or fail, so no `git` is left waiting.
struct Gate(PathBuf);

impl Drop for Gate {
    fn drop(&mut self) {
        let _ = std::fs::write(self.0.join("open"), "");
    }
}

/// A `git` that says it started, then waits until the gate opens (or its folder is gone),
/// then fails.
fn fake_git(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let script = format!(
        "#!/bin/sh\n: > '{d}/started'\nwhile [ ! -e '{d}/open' ] && [ -d '{d}' ]; do sleep 0.02; done\nexit 1\n",
        d = dir.display()
    );
    let git = bin.join("git");
    std::fs::write(&git, script).unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // SAFETY: the only test in this binary, before any thread of its own starts
    unsafe { std::env::set_var("PATH", path) };
}

fn wait_for(path: &Path, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while !path.exists() {
        assert!(Instant::now() < deadline, "timed out waiting for {path:?}");
        std::thread::sleep(Duration::from_millis(5)); // the poll interval, not a wait
    }
}

/// GET /api/health, waiting at most `limit` for the answer.
fn health_within(port: u16, limit: Duration) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(limit))?;
    let request =
        format!("GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

#[test]
fn a_hub_held_by_a_hung_git_leaves_the_server_answering() {
    let root = std::env::temp_dir().join(format!("ccboard-slow-hub-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // canonical, as the locator resolves it (/private/var on macOS)
    let root = std::fs::canonicalize(&root).unwrap();
    let dirs = Dirs {
        claude: root.join("claude"),
        app: root.join("app"),
    };
    let project = root.join("proj");
    let logs = dirs.claude.join("projects").join(encode_project(&project));
    for d in [&dirs.app, &project, &logs, &dirs.claude.join("sessions")] {
        std::fs::create_dir_all(d).unwrap();
    }
    // the session's folder is the project, so the hub reads git for it
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/mixed.jsonl");
    let text = std::fs::read_to_string(fixture).unwrap();
    std::fs::write(
        logs.join("s1.jsonl"),
        text.replace("/Users/dev/demo", &project.to_string_lossy()),
    )
    .unwrap();
    fake_git(&root);
    let running = start(ServeConfig {
        dirs,
        project,
        record: false,
        forced_off: false,
        port: 0,
        allow: Vec::new(),
        shell: Arc::new(NoopShell),
        hello_timeout: Duration::from_secs(5),
    })
    .unwrap();
    let _gate = Gate(root.clone());
    let (port, token) = (running.addr.port(), running.token.clone());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        // every socket says hello first: once git hangs, a new connection waits for the hub
        let mut sockets = Vec::new();
        for _ in 0..3 {
            let mut request = format!("ws://127.0.0.1:{port}/ws")
                .into_client_request()
                .unwrap();
            let origin = format!("http://127.0.0.1:{port}");
            request
                .headers_mut()
                .insert("Origin", origin.parse().unwrap());
            let (mut ws, _) = tokio_tungstenite::connect_async(request).await.unwrap();
            ws.send(Message::text(format!(
                r#"{{"type": "hello", "v": 1, "token": "{token}", "client": "test"}}"#
            )))
            .await
            .unwrap();
            let welcome = ws.next().await.unwrap().unwrap();
            assert!(welcome.to_text().unwrap().contains("welcome"));
            sockets.push(ws);
        }
        for ws in &mut sockets {
            ws.send(Message::text(
                r#"{"type": "subscribe", "sub": "main", "project": null, "history": "tail"}"#,
            ))
            .await
            .unwrap();
        }
        // the hub's next tick reads git for the session, and git hangs
        wait_for(&root.join("started"), Duration::from_secs(10));
        // every socket sends while the hub is busy
        for ws in &mut sockets {
            for _ in 0..3 {
                ws.send(Message::text(r#"{"type": "ping"}"#)).await.unwrap();
            }
        }
    });
    let answer = health_within(port, Duration::from_secs(3));
    assert!(
        answer.as_ref().is_ok_and(|a| a.contains("\"ok\":true")),
        "the server stopped answering while the hub was busy: {answer:?}"
    );
    // the gate first: a `git` still waiting ends before its folder goes
    drop(_gate);
    drop(running);
    let _ = std::fs::remove_dir_all(&root);
}
