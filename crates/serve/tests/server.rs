//! The server: health without a token, the page `no-store`, the WebSocket token and
//! Origin rules, the Tailscale identity gate, the export endpoint. Ported from the
//! reference's monitor, serve and tailscale security tests.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;

use ccboard_core::paths::Dirs;
use ccboard_core::shell::NoopShell;
use ccboard_serve::{Running, ServeConfig, running_port, start};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

struct Server {
    root: PathBuf,
    running: Option<Running>,
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.running.take());
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Server {
    fn port(&self) -> u16 {
        self.running.as_ref().unwrap().addr.port()
    }

    fn token(&self) -> String {
        self.running.as_ref().unwrap().token.clone()
    }
}

/// The wait for `hello` in these tests (the server's own is 10 s).
const HELLO: std::time::Duration = std::time::Duration::from_secs(1);

fn server(allow: &[&str]) -> Server {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "ccboard-serve-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let dirs = Dirs {
        claude: root.join("claude"),
        app: root.join("app"),
    };
    std::fs::create_dir_all(dirs.app.join("archive")).unwrap();
    std::fs::create_dir_all(root.join("proj")).unwrap();
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/mixed.jsonl");
    std::fs::copy(fixture, dirs.app.join("archive/s1.jsonl")).unwrap();
    let cfg = ServeConfig {
        dirs,
        project: root.join("proj"),
        record: false,
        forced_off: false,
        port: 0,
        allow: allow.iter().map(|a| a.to_string()).collect(),
        shell: Arc::new(NoopShell),
        hello_timeout: HELLO,
    };
    Server {
        running: Some(start(cfg).unwrap()),
        root,
    }
}

/// A raw HTTP/1.1 GET: (status, headers and body as text).
fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut request =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    for (k, v) in headers {
        request += &format!("{k}: {v}\r\n");
    }
    request += "\r\n";
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let status = response
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, response)
}

#[test]
fn health_needs_no_token_and_the_page_is_not_cached() {
    let s = server(&[]);
    let (status, body) = get(s.port(), "/api/health", &[]);
    assert_eq!(status, 200);
    assert!(body.contains("\"ok\":true"));
    let (status, page) = get(s.port(), "/", &[]);
    assert_eq!(status, 200);
    assert!(page.to_lowercase().contains("cache-control: no-store"));
    assert!(
        page.contains("<title>ccboard</title>"),
        "the embedded placeholder page"
    );
    assert_eq!(get(s.port(), "/no/such/file.js", &[]).0, 404);
}

#[test]
fn the_server_says_where_it_listens_while_it_runs() {
    let mut s = server(&[]);
    let app = s.root.join("app");
    assert_eq!(running_port(&app), Some(s.port()));
    drop(s.running.take());
    assert_eq!(running_port(&app), None);
}

async fn ws_connect(
    port: u16,
    origin: Option<&str>,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    u16,
> {
    let mut request = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("Origin", origin.parse().unwrap());
    }
    match tokio_tungstenite::connect_async(request).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(r)) => Err(r.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn a_bad_token_is_closed_with_4403() {
    let s = server(&[]);
    rt().block_on(async {
        let mut ws = ws_connect(s.port(), None).await.unwrap();
        ws.send(Message::text(
            r#"{"type": "hello", "v": 1, "token": "wrong", "client": "test"}"#,
        ))
        .await
        .unwrap();
        let msg = ws.next().await.unwrap().unwrap();
        let Message::Close(Some(close)) = msg else {
            panic!("{msg:?}")
        };
        assert_eq!(u16::from(close.code), 4403);
    });
}

#[test]
fn a_socket_that_never_says_hello_is_closed_with_4408() {
    // review.md B.9
    let s = server(&[]);
    rt().block_on(async {
        let mut ws = ws_connect(s.port(), None).await.unwrap();
        let msg = tokio::time::timeout(HELLO * 5, ws.next())
            .await
            .expect("closed by the server")
            .unwrap()
            .unwrap();
        let Message::Close(Some(close)) = msg else {
            panic!("{msg:?}")
        };
        assert_eq!(u16::from(close.code), 4408);
    });
}

#[test]
fn the_right_token_gets_welcome_and_a_subscription() {
    let s = server(&[]);
    let token = s.token();
    rt().block_on(async {
        let mut ws = ws_connect(s.port(), Some(&format!("http://127.0.0.1:{}", s.port())))
            .await
            .unwrap();
        ws.send(Message::text(format!(
            r#"{{"type": "hello", "v": 1, "token": "{token}", "client": "test"}}"#
        )))
        .await
        .unwrap();
        let first: serde_json::Value =
            serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(first["type"], "welcome");
        ws.send(Message::text(
            r#"{"type": "subscribe", "sub": "main", "project": null, "history": "all"}"#,
        ))
        .await
        .unwrap();
        let next: serde_json::Value =
            serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(next["type"], "none", "the project has no session");
        ws.send(Message::text(r#"{"type": "ping"}"#)).await.unwrap();
        let pong: serde_json::Value =
            serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(pong["type"], "pong");
    });
}

#[test]
fn a_foreign_origin_is_refused() {
    let s = server(&[]);
    rt().block_on(async {
        assert_eq!(
            ws_connect(s.port(), Some("https://evil.example"))
                .await
                .err(),
            Some(403)
        );
    });
}

#[test]
fn a_proxied_request_needs_a_tailscale_login() {
    let s = server(&[]);
    assert_eq!(
        get(s.port(), "/", &[("X-Forwarded-For", "100.64.0.2")]).0,
        403
    );
    let me = [
        ("X-Forwarded-For", "100.64.0.2"),
        ("Tailscale-User-Login", "me@example.com"),
    ];
    assert_eq!(get(s.port(), "/", &me).0, 200);
    assert_eq!(
        get(
            s.port(),
            "/api/health",
            &[("X-Forwarded-For", "100.64.0.2")]
        )
        .0,
        403,
        "health too"
    );
}

#[test]
fn only_allowed_logins_pass() {
    let s = server(&["me@example.com"]);
    let me = [
        ("X-Forwarded-For", "100.64.0.2"),
        ("Tailscale-User-Login", "me@example.com"),
    ];
    let other = [
        ("X-Forwarded-For", "100.64.0.2"),
        ("Tailscale-User-Login", "you@example.com"),
    ];
    assert_eq!(get(s.port(), "/", &me).0, 200);
    assert_eq!(get(s.port(), "/", &other).0, 403);
    assert_eq!(get(s.port(), "/", &[]).0, 200, "this machine itself");
}

#[test]
fn export_needs_the_token() {
    let s = server(&[]);
    assert_eq!(get(s.port(), "/api/export/s1?format=md", &[]).0, 401);
    let auth = format!("Bearer {}", s.token());
    let (status, body) = get(
        s.port(),
        "/api/export/s1?format=md",
        &[("Authorization", &auth)],
    );
    assert_eq!(status, 200);
    assert!(body.contains("Fix the greeting"));
    assert_eq!(
        get(
            s.port(),
            "/api/export/..%2Fx?format=md",
            &[("Authorization", &auth)]
        )
        .0,
        400
    );
    assert_eq!(
        get(
            s.port(),
            "/api/export/nope?format=md",
            &[("Authorization", &auth)]
        )
        .0,
        404
    );
}

#[test]
fn stopping_returns_while_a_board_is_still_connected() {
    // the desktop app stops the server on the main thread when it quits; a board
    // connected at that moment must not keep it waiting (issues.md 1)
    let mut s = server(&[]);
    let token = s.token();
    let port = s.port();
    let (connected, is_connected) = std::sync::mpsc::channel();
    let client = std::thread::spawn(move || {
        rt().block_on(async {
            let mut ws = ws_connect(port, None).await.unwrap();
            ws.send(Message::text(format!(
                r#"{{"type": "hello", "v": 1, "token": "{token}", "client": "test"}}"#
            )))
            .await
            .unwrap();
            let _ = ws.next().await; // the welcome
            let _ = connected.send(());
            while let Some(Ok(_)) = ws.next().await {} // stay connected until the server goes
        })
    });
    is_connected
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    let running = s.running.take().unwrap();
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        running.stop();
        let _ = done.send(());
    });
    assert!(
        wait.recv_timeout(std::time::Duration::from_secs(5)).is_ok(),
        "stop() still waiting after 5 s with a board connected"
    );
    let _ = client.join();
}

#[test]
fn user_pane_files_are_served_under_their_csp() {
    let s = server(&[]);
    let folder = s.root.join("pane-src");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>letters</p>").unwrap();
    std::fs::write(
        folder.join("manifest.json"),
        r#"{"id": "letters", "title": "Letters", "permissions": {"network": ["https://api.example.com"]}}"#,
    )
    .unwrap();
    ccboard_core::panes::install(
        &s.root.join("app"),
        &folder,
        &ccboard_core::panes::Accepted::default(),
    )
    .unwrap();
    let (status, text) = get(s.port(), "/panes/letters/index.html", &[]);
    assert_eq!(status, 200);
    let lower = text.to_lowercase();
    assert!(
        lower.contains("content-security-policy: default-src 'none'"),
        "{text}"
    );
    assert!(
        lower.contains("connect-src 'none'"),
        "the origin was not accepted at install: {text}"
    );
    assert!(lower.contains("x-content-type-options: nosniff"));
    assert!(text.ends_with("<p>letters</p>"));
    for missing in [
        "/panes/letters/ccboard-install.json",
        "/panes/letters/manifest.jsonx",
        "/panes/nobody/index.html",
        "/panes/letters/..%2F..%2Fserver.json",
    ] {
        assert_eq!(get(s.port(), missing, &[]).0, 404, "{missing}");
    }
}

#[test]
fn a_server_that_stops_leaves_the_running_ones_file() {
    // review SYS-20: each server writes <app dir>/server.json and whichever stopped first
    // removed it: with the app and `ccboard serve` both up, `ccboard audit` said no
    // server ran while one listened
    let root = std::env::temp_dir().join(format!("ccboard-serve-two-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = Dirs {
        claude: root.join("claude"),
        app: root.join("app"),
    };
    std::fs::create_dir_all(dirs.app.join("archive")).unwrap();
    std::fs::create_dir_all(root.join("proj")).unwrap();
    let config = || ServeConfig {
        dirs: dirs.clone(),
        project: root.join("proj"),
        record: false,
        forced_off: false,
        port: 0,
        allow: Vec::new(),
        shell: Arc::new(NoopShell),
        hello_timeout: HELLO,
    };
    let first = start(config()).unwrap();
    let second = start(config()).unwrap();
    let port = second.addr.port();
    drop(first);
    let info: serde_json::Value = std::fs::read(dirs.app.join("server.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    assert_eq!(info["port"], port, "the running server's file stays");
    drop(second);
    let gone = !dirs.app.join("server.json").exists();
    let _ = std::fs::remove_dir_all(&root);
    assert!(gone, "and goes with it");
}
