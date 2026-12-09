//! The protocol frames: round trips, unknown types and fields, and docs/PROTOCOL.md.

use std::collections::BTreeMap;

use ccboard_core::follow::{LiveSession, LiveState};
use ccboard_core::model::{Event, EventBody, SessionMeta, UserPrompt};
use ccboard_core::protocol::frames::*;
use ccboard_core::state::Op;
use serde_json::{Value, json};

fn every_client_frame() -> Vec<ClientFrame> {
    let sub = || "main".to_string();
    vec![
        ClientFrame::Hello {
            v: 1,
            token: "t".into(),
            client: "board".into(),
        },
        ClientFrame::Subscribe {
            sub: sub(),
            project: None,
            session: Some("s".into()),
            any: Some(false),
            history: HistorySpec::Count(200),
        },
        ClientFrame::Unsubscribe { sub: sub() },
        ClientFrame::Select {
            sub: sub(),
            turn: 3,
            call: Some("toolu_1".into()),
            file: None,
            seq: Some(12),
            src: Some("commands".into()),
        },
        ClientFrame::History {
            sub: sub(),
            turn: 2,
        },
        ClientFrame::StateGet {
            sub: sub(),
            slice: "calls".into(),
        },
        ClientFrame::NotesGet { sub: sub() },
        ClientFrame::NotesSet {
            sub: sub(),
            session: "s1".into(),
            text: "n".into(),
        },
        ClientFrame::MarksGet { sub: sub() },
        ClientFrame::MarksSet {
            sub: sub(),
            session: "s1".into(),
            turns: vec![1, 4],
            marks: Some(vec![MarkWire {
                turn: 4,
                line: Some(40),
                label: "$ make".into(),
            }]),
        },
        ClientFrame::LayoutsList,
        ClientFrame::LayoutGet {
            name: "last".into(),
        },
        ClientFrame::LayoutPut {
            name: "last".into(),
            tree: json!({"view": "commands"}),
        },
        ClientFrame::LayoutDelete { name: "x".into() },
        ClientFrame::SettingsGet,
        ClientFrame::SettingsPut {
            values: BTreeMap::from([("theme".to_string(), json!("dark"))]),
        },
        ClientFrame::Sessions {
            query: Some("demo".into()),
            day: Some("2026-11-24".into()),
        },
        ClientFrame::Search {
            query: "pytest".into(),
            kind: Some("commands".into()),
            limit: Some(10),
        },
        ClientFrame::ProjectFiles { sub: sub() },
        ClientFrame::FileRead {
            sub: sub(),
            path: "/p/a.py".into(),
        },
        ClientFrame::FileChange {
            sub: sub(),
            session: "s".into(),
            call_id: "c".into(),
            path: "/p/a.py".into(),
        },
        ClientFrame::FileHistory {
            sub: sub(),
            path: "/p/a.py".into(),
            limit: Some(5),
        },
        ClientFrame::Stats {
            since: Some(7.0),
            project: None,
        },
        ClientFrame::Days { since: Some(30.0) },
        ClientFrame::Approvals {
            sub: sub(),
            days: Some(30.0),
        },
        ClientFrame::Panes,
        ClientFrame::Query {
            pane: "letters".into(),
            req: 2,
            sql: "SELECT 1".into(),
            params: vec![],
            limit: Some(5),
        },
        ClientFrame::Export {
            session: "s".into(),
            format: "md".into(),
            redact: true,
            full: false,
            turn: Some(2),
        },
        ClientFrame::Replay {
            sub: sub(),
            session: "s".into(),
            speed: 10.0,
        },
        ClientFrame::TaskOutput {
            sub: sub(),
            task_id: "bg1".into(),
        },
        ClientFrame::ReplayPause {
            sub: sub(),
            paused: true,
        },
        ClientFrame::SystemOn { sub: sub() },
        ClientFrame::SystemOff { sub: sub() },
        ClientFrame::Shell {
            action: "open_url".into(),
            args: json!({"url": "https://example.com"}),
        },
        ClientFrame::Ping,
        ClientFrame::Log {
            what: "lock".into(),
            data: json!({"id": "s1", "locked": true})
                .as_object()
                .unwrap()
                .clone(),
        },
        ClientFrame::WebhookTest {
            url: "https://ntfy.sh/x".into(),
        },
    ]
}

fn event() -> Event {
    Event {
        turn: 1,
        seq: 3,
        ts: None,
        sidechain: false,
        uuid: None,
        body: EventBody::UserPrompt(UserPrompt {
            text: "hi".into(),
            queued: false,
            images: 0,
        }),
    }
}

fn every_server_frame() -> Vec<ServerFrame> {
    let sub = || "main".to_string();
    vec![
        ServerFrame::Welcome {
            v: 1,
            server: ServerInfo {
                version: "0.1.0".into(),
                pid: 7,
                started: "2026-11-28T00:00:00.000Z".into(),
            },
        },
        ServerFrame::Session {
            sub: sub(),
            session: SessionInfo {
                id: "s".into(),
                path: "/x/s.jsonl".into(),
                ..SessionInfo::default()
            },
            meta: SessionMeta::default(),
            switched: true,
        },
        ServerFrame::NoSession {
            sub: sub(),
            project: Some("/p".into()),
            recent: vec!["/q".into()],
        },
        ServerFrame::Snapshot {
            sub: sub(),
            events: vec![event()],
            more: true,
            tail_seq: 3,
            before: Some(300),
        },
        ServerFrame::Events {
            sub: sub(),
            events: vec![event()],
            replay: false,
            history: true,
            more: false,
            turn: Some(4),
        },
        ServerFrame::State {
            sub: sub(),
            slice: "turns".into(),
            snapshot: None,
            delta: Some(WireDelta {
                op: Op::Upsert {
                    key: "1".into(),
                    value: json!({"turn": 1}),
                },
            }),
            deltas: None,
        },
        ServerFrame::Status {
            sub: sub(),
            state: LiveState::NeedsApproval,
            detail: Some("permission prompt".into()),
            since: Some(5),
            doing: "$ make".into(),
        },
        ServerFrame::Select {
            sub: sub(),
            turn: 2,
            call: None,
            file: Some("/a.py".into()),
            seq: None,
            src: Some("turns".into()),
            origin: "c1".into(),
        },
        ServerFrame::Recorder {
            sub: sub(),
            on: true,
            stopped: None,
        },
        ServerFrame::System {
            sub: sub(),
            sample: json!({"mem": 1}),
        },
        ServerFrame::Skipped {
            sub: sub(),
            counts: BTreeMap::from([("block:hologram".to_string(), 2)]),
            shapes: BTreeMap::from([(
                "block:hologram".to_string(),
                vec![r#"{"type": string, "data": string}"#.to_string()],
            )]),
        },
        ServerFrame::Notes {
            sub: sub(),
            text: "n".into(),
        },
        ServerFrame::Marks {
            sub: sub(),
            turns: vec![1],
            marks: vec![MarkWire {
                turn: 1,
                line: None,
                label: String::new(),
            }],
        },
        ServerFrame::Layouts {
            names: vec!["last".into()],
        },
        ServerFrame::Layout {
            name: "last".into(),
            tree: Value::Null,
        },
        ServerFrame::Settings {
            values: BTreeMap::new(),
        },
        ServerFrame::Sessions { rows: json!([]) },
        ServerFrame::Search { hits: json!([]) },
        ServerFrame::TaskOutput {
            sub: sub(),
            task_id: "bg1".into(),
            lines: vec!["ok".into()],
            note: String::new(),
        },
        ServerFrame::ReplayState {
            sub: sub(),
            speed: 10.0,
            paused: false,
            done: true,
        },
        ServerFrame::ProjectFiles {
            sub: sub(),
            root: "/p".into(),
            paths: vec!["/p/a.py".into()],
            truncated: false,
        },
        ServerFrame::File {
            sub: sub(),
            path: "/p/a.py".into(),
            content: Some("x".into()),
            note: String::new(),
        },
        ServerFrame::FileChange {
            sub: sub(),
            session: "s".into(),
            call_id: "c".into(),
            path: "/p/a.py".into(),
            files: json!([]),
            note: String::new(),
        },
        ServerFrame::FileHistory {
            sub: sub(),
            path: "/p/a.py".into(),
            rows: json!([]),
        },
        ServerFrame::Stats { rows: json!([]) },
        ServerFrame::Days {
            rows: json!([{"day": "2026-11-24", "sessions": 1, "turns": 3}]),
        },
        ServerFrame::Approvals {
            sub: sub(),
            rows: json!([{"rule": "Bash(npm test:*)", "example": "npm test", "count": 2, "last": 1.0}]),
        },
        ServerFrame::Panes { panes: json!([]) },
        ServerFrame::PaneReload {
            id: "letters".into(),
        },
        ServerFrame::Query {
            pane: "letters".into(),
            req: 2,
            result: json!(null),
            error: Some("no".into()),
        },
        ServerFrame::Export {
            session: "s".into(),
            format: "md".into(),
            name: "x.md".into(),
            content: "# x".into(),
        },
        ServerFrame::Error {
            code: "bad_frame".into(),
            message: "?".into(),
            sub: None,
        },
        ServerFrame::Pong,
        ServerFrame::Live {
            sessions: vec![LiveSession {
                id: "s1".into(),
                cwd: "/p".into(),
                state: LiveState::Working,
                since: Some(1),
                started: Some(0),
                pid: Some(42),
                has_log: true,
            }],
        },
        ServerFrame::WebhookTest {
            ok: true,
            message: "sent (200)".into(),
        },
    ]
}

fn type_of(v: &impl serde::Serialize) -> String {
    serde_json::to_value(v).unwrap()["type"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn client_frames_round_trip() {
    let frames = every_client_frame();
    let types: Vec<String> = frames.iter().map(type_of).collect();
    assert_eq!(types, CLIENT_TYPES, "one case per frame type");
    for frame in frames {
        let text = serde_json::to_string(&frame).unwrap();
        assert_eq!(parse_client(&text), Some(frame), "{text}");
    }
}

/// Every server frame type, by its place in [`SERVER_TYPES`]: an exhaustive `match` with
/// no catch-all, so a new variant does not compile until it is listed here, in
/// `every_server_frame` and in `SERVER_TYPES` (review PRO-18).
fn place(frame: &ServerFrame) -> Option<usize> {
    Some(match frame {
        ServerFrame::Welcome { .. } => 0,
        ServerFrame::Session { .. } => 1,
        ServerFrame::NoSession { .. } => 2,
        ServerFrame::Snapshot { .. } => 3,
        ServerFrame::Events { .. } => 4,
        ServerFrame::State { .. } => 5,
        ServerFrame::Status { .. } => 6,
        ServerFrame::Select { .. } => 7,
        ServerFrame::Recorder { .. } => 8,
        ServerFrame::System { .. } => 9,
        ServerFrame::Skipped { .. } => 10,
        ServerFrame::Notes { .. } => 11,
        ServerFrame::Marks { .. } => 12,
        ServerFrame::Layouts { .. } => 13,
        ServerFrame::Layout { .. } => 14,
        ServerFrame::Settings { .. } => 15,
        ServerFrame::Sessions { .. } => 16,
        ServerFrame::Search { .. } => 17,
        ServerFrame::TaskOutput { .. } => 18,
        ServerFrame::ReplayState { .. } => 19,
        ServerFrame::ProjectFiles { .. } => 20,
        ServerFrame::File { .. } => 21,
        ServerFrame::FileChange { .. } => 22,
        ServerFrame::FileHistory { .. } => 23,
        ServerFrame::Stats { .. } => 24,
        ServerFrame::Days { .. } => 25,
        ServerFrame::Approvals { .. } => 26,
        ServerFrame::Panes { .. } => 27,
        ServerFrame::PaneReload { .. } => 28,
        ServerFrame::Query { .. } => 29,
        ServerFrame::Export { .. } => 30,
        ServerFrame::Error { .. } => 31,
        ServerFrame::Pong => 32,
        ServerFrame::Live { .. } => 33,
        ServerFrame::WebhookTest { .. } => 34,
        ServerFrame::Unknown => return None,
    })
}

#[test]
fn server_frames_round_trip() {
    let frames = every_server_frame();
    // the cases, built from the exhaustive match: each type once, in SERVER_TYPES' order
    let places: Vec<Option<usize>> = frames.iter().map(place).collect();
    let all: Vec<Option<usize>> = (0..SERVER_TYPES.len()).map(Some).collect();
    assert_eq!(places, all, "one case per frame type, in order");
    let types: Vec<String> = frames.iter().map(type_of).collect();
    assert_eq!(types, SERVER_TYPES, "one case per frame type");
    for frame in frames {
        let text = serde_json::to_string(&frame).unwrap();
        assert_eq!(parse_server(&text), Some(frame), "{text}");
    }
}

#[test]
fn unknown_types_and_fields_are_ignored() {
    assert_eq!(
        parse_client(r#"{"type": "teleport", "where": "mars"}"#),
        Some(ClientFrame::Unknown)
    );
    assert_eq!(
        parse_client(r#"{"type": "ping", "extra": [1, 2]}"#),
        Some(ClientFrame::Ping)
    );
    let sub = parse_client(
        r#"{"type": "subscribe", "sub": "main", "project": null, "history": "all", "future": true}"#,
    );
    assert!(
        matches!(sub, Some(ClientFrame::Subscribe { history: HistorySpec::Named(h), .. }) if h == "all")
    );
    assert_eq!(parse_client("not json"), None);
    assert_eq!(parse_client("[1]"), None);
    assert_eq!(
        parse_server(r#"{"type": "hologram"}"#),
        Some(ServerFrame::Unknown)
    );
    assert_eq!(
        parse_server(r#"{"type": "pong", "new": 1}"#),
        Some(ServerFrame::Pong)
    );
}

#[test]
fn the_wire_form_of_some_frames() {
    let hello = serde_json::to_value(&every_client_frame()[0]).unwrap();
    assert_eq!(
        hello,
        json!({"type": "hello", "v": 1, "token": "t", "client": "board"})
    );
    let state = serde_json::to_value(&every_server_frame()[5]).unwrap();
    assert_eq!(
        state,
        json!({"type": "state", "sub": "main", "slice": "turns", "delta": {"op": "upsert", "key": "1", "value": {"turn": 1}}})
    );
    let status = serde_json::to_value(&every_server_frame()[6]).unwrap();
    assert_eq!(status["state"], "needs_approval");
    let event = serde_json::to_value(&every_server_frame()[4]).unwrap();
    assert_eq!(event["events"][0]["kind"], "UserPrompt");
}

#[test]
fn the_protocol_document_names_every_frame() {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/PROTOCOL.md"
    ))
    .unwrap();
    let section = |head: &str| -> Vec<String> {
        let start = doc.find(head).unwrap();
        let rest = &doc[start + head.len()..];
        let end = rest.find("\n## ").unwrap_or(rest.len());
        rest[..end]
            .lines()
            .filter(|l| l.starts_with("| `"))
            .flat_map(|l| {
                l.split('|')
                    .nth(1)
                    .unwrap()
                    .split('/')
                    .map(|t| t.trim().trim_matches('`').to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let mut client = section("## Client to server");
    let mut server = section("## Server to client");
    client.sort();
    server.sort();
    let mut want_client: Vec<String> = CLIENT_TYPES.iter().map(|s| s.to_string()).collect();
    let mut want_server: Vec<String> = SERVER_TYPES.iter().map(|s| s.to_string()).collect();
    want_client.sort();
    want_server.sort();
    assert_eq!(client, want_client, "docs/PROTOCOL.md client frames");
    assert_eq!(server, want_server, "docs/PROTOCOL.md server frames");
}

#[test]
fn a_ticks_changes_to_a_slice_travel_in_one_state_frame() {
    // review PRO-14
    let frame = ServerFrame::State {
        sub: "main".into(),
        slice: "calls".into(),
        snapshot: None,
        delta: None,
        deltas: Some(vec![
            WireDelta {
                op: Op::Upsert {
                    key: "c1".into(),
                    value: json!({"id": "c1"}),
                },
            },
            WireDelta {
                op: Op::Remove {
                    key: "c0".into(),
                    dropped: None,
                },
            },
        ]),
    };
    let text = serde_json::to_string(&frame).unwrap();
    let wire: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(wire["deltas"][0]["op"], "upsert");
    assert_eq!(wire["deltas"][1]["key"], "c0");
    assert!(wire.get("delta").is_none());
    assert_eq!(parse_server(&text), Some(frame));
}

/// Each frame type's fields, read from the source of an enum in frames.rs: a variant's
/// wire type is its name in snake_case (or its `rename`), its fields the lines
/// `name: Type,` of its body.
fn fields_in_source(src: &str, enum_name: &str) -> Vec<(String, Vec<String>)> {
    let start = src.find(&format!("pub enum {enum_name}")).unwrap();
    let body = &src[start..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut rename: Option<String> = None;
    for line in body.lines() {
        let t = line.trim();
        if let Some(r) = t.strip_prefix("#[serde(rename = \"") {
            rename = r.split('"').next().map(str::to_string);
        }
        let variant = line.strip_prefix("    ").filter(|l| {
            l.starts_with(|c: char| c.is_ascii_uppercase())
                && (l.ends_with(" {") || l.ends_with(','))
        });
        if let Some(v) = variant {
            let name = v.trim_end_matches(" {").trim_end_matches(',');
            let snake: String = name
                .chars()
                .enumerate()
                .flat_map(|(i, c)| {
                    let lower = c.to_ascii_lowercase();
                    if c.is_ascii_uppercase() && i > 0 {
                        vec!['_', lower]
                    } else {
                        vec![lower]
                    }
                })
                .collect();
            out.push((rename.take().unwrap_or(snake), Vec::new()));
        } else if let (Some(field), Some(last)) = (
            line.strip_prefix("        ")
                .filter(|l| !l.starts_with(' ') && !l.starts_with("//") && !l.starts_with('#'))
                .and_then(|l| l.split_once(": ").map(|(f, _)| f.trim_start_matches("r#"))),
            out.last_mut(),
        ) {
            last.1.push(field.to_string());
        }
    }
    out.retain(|(t, _)| t != "unknown");
    out
}

#[test]
fn the_protocol_document_names_every_field() {
    // the 3c "done when": PROTOCOL.md names every frame and every field the code has
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let doc = std::fs::read_to_string(format!("{root}/docs/PROTOCOL.md")).unwrap();
    let src =
        std::fs::read_to_string(format!("{root}/crates/core/src/protocol/frames.rs")).unwrap();
    let row = |section: &str, t: &str| -> Option<String> {
        let start = doc.find(section)?;
        let rest = &doc[start..];
        let rest = &rest[..rest[3..].find("\n## ").map_or(rest.len(), |e| e + 3)];
        rest.lines()
            .filter(|l| l.starts_with("| `"))
            .find(|l| {
                l.split('|')
                    .nth(1)
                    .unwrap()
                    .split('/')
                    .any(|x| x.trim().trim_matches('`') == t)
            })
            // the rest of the row: a cell may hold an escaped `\|`
            .map(|l| l.splitn(3, '|').nth(2).unwrap_or("").to_string())
    };
    let mut missing = Vec::new();
    for (section, enum_name) in [
        ("## Client to server", "ClientFrame"),
        ("## Server to client", "ServerFrame"),
    ] {
        let found = fields_in_source(&src, enum_name);
        assert!(found.len() > 30, "{enum_name}: {found:?}");
        for (t, fields) in found {
            let Some(cells) = row(section, &t) else {
                missing.push(format!("{t}: no row"));
                continue;
            };
            for f in fields {
                let named = cells.match_indices(&format!("`{f}")).any(|(i, m)| {
                    !cells[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
                });
                if !named {
                    missing.push(format!("{t}.{f}"));
                }
            }
        }
    }
    assert!(missing.is_empty(), "not in docs/PROTOCOL.md: {missing:?}");
}

#[test]
fn a_layout_put_without_a_tree_is_read() {
    // review PRO-19: PROTOCOL.md says `tree?`; without it the frame failed to parse and was
    // dropped
    assert_eq!(
        parse_client(r#"{"type": "layout_put", "name": "empty"}"#),
        Some(ClientFrame::LayoutPut {
            name: "empty".into(),
            tree: Value::Null,
        })
    );
}

#[test]
fn the_live_frame_carries_the_pid() {
    // follow plan FLW-2: the board tells a `/clear` (same process, a new id) by the pid
    let live = every_server_frame()
        .into_iter()
        .find(|f| type_of(f) == "live")
        .unwrap();
    let v = serde_json::to_value(&live).unwrap();
    assert_eq!(v["sessions"][0]["pid"], 42);
}
