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
