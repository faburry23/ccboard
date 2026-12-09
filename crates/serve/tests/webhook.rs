//! The webhook (step 6.2): a fake endpoint receives the JSON; the payload is the state only.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use ccboard_core::shell::{Alert, NoopShell, Shell};
use ccboard_serve::webhook::{WebhookShell, payload};
use serde_json::{Value, json};

fn alert(url: String) -> Alert {
    Alert {
        event: "finding",
        session: "s1".into(),
        turn: 4,
        state: "working".into(),
        kind: Some("danger"),
        url,
    }
}

#[test]
fn a_fake_endpoint_receives_the_json() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    let (got, received) = channel();
    std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        // read the head, then the body by its length
        loop {
            let n = conn.read(&mut chunk).unwrap();
            buf.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&buf).to_string();
            if let Some(end) = text.find("\r\n\r\n") {
                let length: usize = text[..end]
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse().ok())?
                    })
                    .unwrap_or(0);
                if buf.len() >= end + 4 + length {
                    let head = text[..end].to_string();
                    let body = String::from_utf8_lossy(&buf[end + 4..end + 4 + length]).to_string();
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
                    got.send((head, body)).unwrap();
                    return;
                }
            }
        }
    });
    let shell = WebhookShell::new(Arc::new(NoopShell));
    shell.alert(&alert(url));
    let (head, body) = received.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(head.starts_with("POST /hook HTTP/1.1"), "{head}");
    assert!(
        head.to_lowercase()
            .contains("content-type: application/json")
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        body,
        json!({"event": "finding", "session": "s1", "turn": 4, "state": "working", "kind": "danger"})
    );
}

#[test]
fn the_payload_is_the_state_only() {
    let body: Value =
        serde_json::from_str(&payload(&alert("https://example.com/x".into()))).unwrap();
    let keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["event", "session", "turn", "state", "kind"]);
    let finished = Alert {
        event: "finished",
        kind: None,
        state: "your_turn".into(),
        ..alert("https://example.com/x".into())
    };
    assert_eq!(
        serde_json::from_str::<Value>(&payload(&finished)).unwrap()["kind"],
        Value::Null
    );
}

/// A host Shell that writes down each call it gets.
#[derive(Default)]
struct Recording(std::sync::Mutex<Vec<&'static str>>);

impl Recording {
    fn got(&self, what: &'static str) {
        self.0.lock().unwrap().push(what);
    }
}

impl Shell for Recording {
    fn notify(&self, _: &str, _: &str, _: &str, _: u32) {
        self.got("notify");
    }
    fn open_url(&self, _: &str) {
        self.got("open_url");
    }
    fn set_tray(&self, _: &ccboard_core::shell::TrayInfo) {
        self.got("set_tray");
    }
    fn save_file(&self, _: &str, _: &[u8]) -> std::io::Result<Option<std::path::PathBuf>> {
        self.got("save_file");
        Ok(None)
    }
    fn page(&self, _: &str, _: ccboard_core::shell::PageOp) {
        self.got("page");
    }
    fn alert(&self, _: &Alert) {
        self.got("alert");
    }
    fn recording(&self, _: bool) {
        self.got("recording");
    }
    fn launch_at_login(&self, _: bool) {
        self.got("launch_at_login");
    }
}

#[test]
fn every_shell_method_reaches_the_host() {
    // review SYS-1 = SYS-8: WebhookShell did not forward `recording`, so the trait's empty
    // default ran and the tray's Recording item never followed the settings screen
    let host = Arc::new(Recording::default());
    let shell = WebhookShell::new(host.clone());
    shell.notify("t", "b", "s1", 1);
    shell.open_url("https://example.com");
    shell.set_tray(&ccboard_core::shell::TrayInfo::of(
        ccboard_core::follow::LiveState::Working,
    ));
    let _ = shell.save_file("x.md", b"x");
    shell.page("p1", ccboard_core::shell::PageOp::Hide);
    shell.alert(&alert(String::new()));
    shell.recording(false);
    shell.launch_at_login(true);
    assert_eq!(
        *host.0.lock().unwrap(),
        [
            "notify",
            "open_url",
            "set_tray",
            "save_file",
            "page",
            "alert",
            "recording",
            "launch_at_login"
        ]
    );
}

/// One request answered with `status`; the body it carried comes back on the channel.
fn endpoint(status: &'static str) -> (String, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/s3cret-topic", listener.local_addr().unwrap());
    let (got, received) = channel();
    std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = conn.read(&mut chunk).unwrap();
            buf.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&buf).to_string();
            if let Some(end) = text.find("\r\n\r\n") {
                let length: usize = text[..end]
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse().ok())?
                    })
                    .unwrap_or(0);
                if buf.len() >= end + 4 + length {
                    let body = String::from_utf8_lossy(&buf[end + 4..end + 4 + length]).to_string();
                    let reply = format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n");
                    let _ = conn.write_all(reply.as_bytes());
                    got.send(body).unwrap();
                    return;
                }
            }
        }
    });
    (url, received)
}

#[test]
fn the_test_post_says_the_status_whatever_it_is() {
    let (url, received) = endpoint("200 OK");
    assert_eq!(ccboard_serve::webhook::test_post(&url), Ok(200));
    let body: Value =
        serde_json::from_str(&received.recv_timeout(Duration::from_secs(10)).unwrap()).unwrap();
    assert_eq!(
        body,
        json!({"event": "test", "session": "", "turn": 0, "state": "test", "kind": null})
    );
    // a refusal is an answer, not an error: the board shows it
    let (url, _received) = endpoint("403 Forbidden");
    assert_eq!(ccboard_serve::webhook::test_post(&url), Ok(403));
}

#[test]
fn a_failed_test_post_never_shows_the_secret() {
    // a port nobody listens on
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/s3cret-topic", listener.local_addr().unwrap());
    drop(listener);
    let err = ccboard_serve::webhook::test_post(&url).unwrap_err();
    assert!(!err.contains("s3cret"), "{err}");
    let err = ccboard_serve::webhook::test_post("ntfy.sh/s3cret").unwrap_err();
    assert!(err.contains("https://"), "{err}");
}
