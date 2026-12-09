//! The hub with fake clients: queues, slow clients, session switches, subscriptions
//! without a session, select, history, state, requests, idle followers, status.

mod common;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ccboard_core::follow::LiveState;
use ccboard_core::follow::locator::encode_project;
use ccboard_core::paths::Dirs;
use ccboard_core::protocol::frames::{ServerFrame, parse_server};
use ccboard_core::protocol::hub::{CLEAN_FIRST, Hub, HubConfig, QUEUE_MAX};
use ccboard_core::shell::{NoopShell, Shell};
use common::{TempDir, append, fixtures, in_json, set_mtime, wait_until};
use serde_json::{Value, json};

struct Setup {
    _tmp: TempDir,
    dirs: Dirs,
    project: PathBuf,
}

fn setup() -> Setup {
    let tmp = TempDir::new();
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    let project = tmp.join("proj");
    for d in [
        dirs.claude.join("sessions"),
        dirs.app.clone(),
        project.clone(),
    ] {
        std::fs::create_dir_all(d).unwrap();
    }
    Setup {
        _tmp: tmp,
        dirs,
        project,
    }
}

impl Setup {
    fn logs(&self) -> PathBuf {
        let d = self
            .dirs
            .claude
            .join("projects")
            .join(encode_project(&self.project));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn log(&self, fixture: &str, id: &str) -> PathBuf {
        let path = self.logs().join(format!("{id}.jsonl"));
        // written, not copied: a copy can keep the original's creation time
        std::fs::write(&path, std::fs::read(fixtures().join(fixture)).unwrap()).unwrap();
        path
    }

    fn hub(&self, record: bool) -> Arc<Hub> {
        Hub::new(HubConfig {
            dirs: self.dirs.clone(),
            project: self.project.clone(),
            record,
            forced_off: false,
            shell: Arc::new(NoopShell),
        })
    }
}

/// Every frame waiting in a queue, parsed.
fn drain(rx: &Receiver<String>) -> Vec<Value> {
    let mut out = Vec::new();
    while let Ok(text) = rx.try_recv() {
        assert!(
            parse_server(&text).is_some(),
            "a frame the client can read: {text}"
        );
        out.push(serde_json::from_str(&text).unwrap());
    }
    out
}

fn types(frames: &[Value]) -> Vec<String> {
    frames
        .iter()
        .map(|f| f["type"].as_str().unwrap().to_string())
        .collect()
}

/// Ticks at `at` until a frame of `kind` came: a new session is read on a worker and
/// followed on a later tick (review PRO-6). Every frame drained meanwhile.
fn tick_until(hub: &Hub, rx: &Receiver<String>, at: Instant, kind: &str) -> Vec<Value> {
    let mut frames = Vec::new();
    wait_until(
        || {
            hub.tick_at(at);
            frames.extend(drain(rx));
            frames.iter().any(|f| f["type"] == kind)
        },
        Duration::from_secs(10),
        kind,
    );
    frames
}

fn subscribe(hub: &Hub, id: u64, sub: &str) {
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": sub, "project": null, "history": "all"}).to_string(),
    );
}

#[test]
fn a_new_client_gets_welcome_then_session_snapshot_slices_and_status() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    let frames = drain(&rx);
    let t = types(&frames);
    assert_eq!(&t[..3], ["welcome", "session", "snapshot"]);
    assert_eq!(frames[1]["sub"], "main");
    assert_eq!(frames[1]["session"]["id"], "s1");
    assert!(
        t.iter().filter(|x| *x == "state").count() >= 15,
        "every slice"
    );
    assert!(t.contains(&"status".to_string()));
    let events = frames[2]["events"].as_array().unwrap();
    assert!(!events.is_empty() && frames[2]["more"] == false);
    hub.receive(id, r#"{"type": "ping"}"#);
    assert_eq!(types(&drain(&rx)), ["pong"]);
}

#[test]
fn a_session_followed_before_its_log_exists_is_read_once_the_log_comes() {
    // owner's note 23: the board subscribes a new session by id as soon as it runs, and
    // Claude Code writes its log only when the conversation starts; the hub followed a
    // path that never existed, so the session said "working" and no pane moved
    let s = setup();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "main", "project": null, "session": "late1", "history": "all"})
            .to_string(),
    );
    let start = Instant::now();
    hub.tick_at(start);
    drain(&rx);
    s.log("mixed.jsonl", "late1");
    // the next look finds it: its turns arrive
    let frames = tick_until(&hub, &rx, start + Duration::from_secs(2), "snapshot");
    let snapshot = frames.iter().rfind(|f| f["type"] == "snapshot").unwrap();
    assert!(
        !snapshot["events"].as_array().unwrap().is_empty(),
        "the log's events: {snapshot}"
    );
}

#[test]
fn a_board_log_line_keeps_short_plain_facts_only() {
    // owner's note 20: the board says why it followed or asked; nothing of a session
    use ccboard_core::protocol::hub::{BOARD_TEXT_MAX, board_line};
    let data = json!({
        "added": ["s2", "s3"],
        "locked": true,
        "count": 2,
        "long": "x".repeat(500),
        "nested": {"prompt": "rm -rf ~/secret-project"},
        "mixed": ["a", {"text": "secret"}, 3]
    });
    let line = board_line("live change", data.as_object().unwrap());
    assert!(line.starts_with("board: live change "), "{line}");
    assert!(
        line.contains(r#"added=["s2","s3"]"#) && line.contains("locked=true"),
        "{line}"
    );
    assert!(line.contains(r#"mixed=["a",3]"#), "{line}");
    assert!(
        line.contains(&format!("long={:?}", "x".repeat(BOARD_TEXT_MAX))),
        "{line}"
    );
    assert!(
        !line.contains("secret") && !line.contains("nested"),
        "{line}"
    );
    // the hub takes the frame and answers nothing
    let s = setup();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    drain(&rx);
    hub.receive(
        id,
        &json!({"type": "log", "what": "lock", "data": {"id": "s1"}}).to_string(),
    );
    assert_eq!(types(&drain(&rx)), Vec::<String>::new());
}

#[test]
fn the_heartbeat_says_who_is_connected_and_how_far_each_session_is_read() {
    // owner's note 20: the hub's side of an empty board: nothing to give, or still reading
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    tick_until(&hub, &rx, Instant::now(), "snapshot");
    let beat = hub.beat();
    assert_eq!((beat.clients, beat.followers), (1, 1));
    let one = &beat.sessions[0];
    assert_eq!(one.id, "s1");
    assert_eq!(one.behind_kb, 0, "read to the end");
    assert!(one.events > 0 && one.log_mb > 0.0, "{one:?}");
    // a line written and not read yet shows as behind
    append(&log, &vec![b'x'; 4000]);
    assert!(hub.beat().sessions[0].behind_kb >= 3, "{:?}", hub.beat());
}

#[test]
fn the_slow_client_is_dropped_and_the_fast_one_gets_every_frame() {
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (fast, fast_rx) = hub.connect();
    let (slow, slow_rx) = hub.connect();
    subscribe(&hub, fast, "a");
    subscribe(&hub, slow, "b");
    let mut got = drain(&fast_rx).len();
    let mut i = 0;
    while hub.clients() == 2 {
        i += 1;
        let line = json!({"type": "user", "timestamp": "2026-11-24T11:00:00.000Z", "message": {"content": format!("prompt {i}")}});
        append(&log, format!("{line}\n").as_bytes());
        hub.tick();
        let frames = drain(&fast_rx);
        assert!(!frames.is_empty(), "the fast client hears about every line");
        got += frames.len();
        assert!(i < 10 * QUEUE_MAX, "the slow client was never dropped");
    }
    assert_eq!(hub.clients(), 1);
    assert!(got > QUEUE_MAX);
    let waiting = drain(&slow_rx).len();
    assert_eq!(waiting, QUEUE_MAX, "the slow one had a full queue");
    assert_eq!(
        slow_rx.try_recv(),
        Err(TryRecvError::Disconnected),
        "and its queue is closed"
    );
}

#[test]
fn a_new_session_in_the_project_is_sent_as_a_switch() {
    let s = setup();
    s.log("mixed.jsonl", "first");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    drain(&rx);
    s.log("tasks.jsonl", "second");
    let frames = tick_until(
        &hub,
        &rx,
        Instant::now() + Duration::from_secs(2),
        "session",
    );
    let session = frames
        .iter()
        .find(|f| f["type"] == "session")
        .expect("a session frame");
    assert_eq!(
        (
            session["session"]["id"].clone(),
            session["switched"].clone()
        ),
        (json!("second"), json!(true))
    );
}

#[test]
fn a_project_without_a_session_gets_none_then_the_session_when_it_appears() {
    let s = setup();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let frames = drain(&rx);
    assert_eq!(types(&frames), ["welcome", "none"]);
    assert_eq!(
        frames[1]["project"],
        json!(ccboard_core::paths::canonical(&s.project).unwrap())
    );
    s.log("tasks.jsonl", "late");
    let frames = tick_until(
        &hub,
        &rx,
        Instant::now() + Duration::from_secs(2),
        "session",
    );
    let session = frames
        .iter()
        .find(|f| f["type"] == "session")
        .expect("a session frame");
    assert_eq!(session["session"]["id"], "late");
}

#[test]
fn select_goes_to_every_other_client_on_the_session() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (a, a_rx) = hub.connect();
    let (b, b_rx) = hub.connect();
    subscribe(&hub, a, "main");
    subscribe(&hub, b, "other");
    drain(&a_rx);
    drain(&b_rx);
    hub.receive(
        a,
        &json!({"type": "select", "sub": "main", "turn": 2, "file": "/x.py"}).to_string(),
    );
    assert!(drain(&a_rx).is_empty(), "not back to the sender");
    let got = drain(&b_rx);
    assert_eq!(types(&got), ["select"]);
    assert_eq!(
        (
            got[0]["sub"].clone(),
            got[0]["turn"].clone(),
            got[0]["file"].clone()
        ),
        (json!("other"), json!(2), json!("/x.py"))
    );
}

#[test]
fn history_and_state_on_demand() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    drain(&rx);
    hub.receive(
        id,
        &json!({"type": "history", "sub": "main", "turn": 2}).to_string(),
    );
    let frames = drain(&rx);
    assert_eq!(frames[0]["history"], true);
    assert!(
        frames[0]["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["turn"] == 2)
    );
    hub.receive(
        id,
        &json!({"type": "state_get", "sub": "main", "slice": "turns"}).to_string(),
    );
    let frames = drain(&rx);
    assert_eq!(frames[0]["snapshot"]["turns"]["1"]["commands"], 5);
    hub.receive(
        id,
        &json!({"type": "state_get", "sub": "main", "slice": "nope"}).to_string(),
    );
    assert_eq!(drain(&rx)[0]["type"], "error");
}

#[test]
fn history_tail_and_counts() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "t", "project": null, "history": "tail"}).to_string(),
    );
    let frames = drain(&rx);
    let snap = frames.iter().find(|f| f["type"] == "snapshot").unwrap();
    assert!(snap["events"].as_array().unwrap().is_empty());
    assert!(snap["tail_seq"].as_u64().unwrap() > 0);
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "n", "project": null, "history": 3}).to_string(),
    );
    let frames = drain(&rx);
    let snap = frames.iter().find(|f| f["type"] == "snapshot").unwrap();
    assert_eq!(snap["events"].as_array().unwrap().len(), 3);
}

#[test]
fn a_big_history_comes_in_chunks_under_a_megabyte() {
    let s = setup();
    let path = s.logs().join("big.jsonl");
    let out = "x".repeat(50_000);
    for i in 0..60 {
        let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": format!("t{i}"), "name": "Bash", "input": {"command": "cat"}}]}});
        let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": format!("t{i}"), "content": out}]}});
        append(&path, format!("{call}\n{result}\n").as_bytes());
    }
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let snaps: Vec<Value> = drain(&rx)
        .into_iter()
        .filter(|f| f["type"] == "snapshot")
        .collect();
    assert!(snaps.len() >= 3, "{} chunks", snaps.len());
    assert!(snaps.iter().all(|f| f.to_string().len() < 1_100_000));
    let mores: Vec<bool> = snaps.iter().map(|f| f["more"].as_bool().unwrap()).collect();
    assert!(mores[..mores.len() - 1].iter().all(|m| *m) && !mores[mores.len() - 1]);
    let total: usize = snaps
        .iter()
        .map(|f| f["events"].as_array().unwrap().len())
        .sum();
    assert_eq!(total, 120);
}

/// The frames of a history answer read again on a worker: ticks until they come.
fn history_answer(hub: &Hub, rx: &Receiver<String>) -> Vec<Value> {
    let mut frames = Vec::new();
    wait_until(
        || {
            hub.tick();
            frames.extend(drain(rx).into_iter().filter(|f| f["history"] == true));
            frames.last().is_some_and(|f| f["more"] != true)
        },
        Duration::from_secs(10),
        "a history answer",
    );
    frames
}

#[test]
fn history_of_a_turn_no_longer_kept_reads_it_from_the_log() {
    // review.md B.7: turn 1 is older than the follower keeps; it is read again from
    // where it starts, with the same turn and seq as a reading from line 1
    use ccboard_core::follow::follower::HISTORY_MAX;
    let s = setup();
    let path = s.logs().join("long.jsonl");
    let prompt =
        |text: String| json!({"type": "user", "message": {"role": "user", "content": text}});
    let answer = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "first answer"}]}});
    let mut data = format!("{}\n{answer}\n", prompt("first".into()));
    for i in 0..HISTORY_MAX + 50 {
        data.push_str(&format!("{}\n", prompt(format!("p{i}"))));
    }
    std::fs::write(&path, data).unwrap();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    drain(&rx);
    hub.receive(
        id,
        &json!({"type": "history", "sub": "main", "turn": 1}).to_string(),
    );
    // read again on a worker; the next tick sends it (review PRO-6)
    let frames = history_answer(&hub, &rx);
    let events: Vec<&Value> = frames
        .iter()
        .flat_map(|f| f["events"].as_array().unwrap())
        .collect();
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(events.iter().all(|e| e["turn"] == 1));
    assert_eq!(events[0]["seq"], 1);
    assert_eq!(events[0]["text"], "first");
    assert_eq!(events[1]["seq"], 2);
    // and one far in the middle
    hub.receive(
        id,
        &json!({"type": "history", "sub": "main", "turn": 101}).to_string(),
    );
    let frames = history_answer(&hub, &rx);
    let e = &frames[0]["events"][0];
    assert_eq!(
        (e["turn"].as_u64(), e["seq"].as_u64()),
        (Some(101), Some(102))
    );
    assert_eq!(e["text"], "p99");
}

#[test]
fn live_events_and_deltas() {
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "live1", "name": "Bash", "input": {"command": "make test"}}]}});
    append(&log, format!("{call}\n").as_bytes());
    hub.tick();
    let frames = drain(&rx);
    let events = frames.iter().find(|f| f["type"] == "events").unwrap();
    assert_eq!(
        (
            events["events"][0]["kind"].clone(),
            events["replay"].clone()
        ),
        (json!("ToolCall"), json!(false))
    );
    let delta = frames
        .iter()
        .find(|f| f["type"] == "state" && f["slice"] == "calls")
        .unwrap();
    assert_eq!(
        (delta["delta"]["op"].clone(), delta["delta"]["key"].clone()),
        (json!("upsert"), json!("live1"))
    );
}

#[test]
fn status_on_change_and_every_five_seconds() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let start = Instant::now();
    hub.tick_at(start);
    drain(&rx);
    hub.tick_at(start + Duration::from_secs(1));
    assert!(
        !types(&drain(&rx)).contains(&"status".to_string()),
        "no change, not due"
    );
    hub.tick_at(start + Duration::from_secs(6));
    assert!(
        types(&drain(&rx)).contains(&"status".to_string()),
        "due again"
    );
}

#[test]
fn a_follower_is_closed_thirty_seconds_after_its_last_subscription() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, _rx) = hub.connect();
    subscribe(&hub, id, "main");
    assert_eq!(hub.followers(), 1);
    hub.receive(id, r#"{"type": "unsubscribe", "sub": "main"}"#);
    hub.tick_at(Instant::now() + Duration::from_secs(10));
    assert_eq!(hub.followers(), 1, "kept a while");
    hub.tick_at(Instant::now() + Duration::from_secs(31));
    assert_eq!(hub.followers(), 0);
}

#[test]
fn a_silent_client_is_dropped_after_a_minute() {
    let s = setup();
    let hub = s.hub(false);
    let (_id, rx) = hub.connect();
    drain(&rx);
    hub.tick_at(Instant::now() + Duration::from_secs(61));
    assert_eq!(hub.clients(), 0);
    // told why first, not left to the socket's "too far behind" (review PRO-15)
    let told = drain(&rx);
    assert_eq!(
        (told.len(), told.first().map(|f| f["code"].clone())),
        (1, Some(json!("silent"))),
        "{told:?}"
    );
    assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn notes_for_another_session_are_refused() {
    // review PAN-1: a save typed for one session must never land in the one `sub`
    // follows when it arrives
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    ask(json!({"type": "notes_set", "sub": "main", "session": "s1", "text": "s1's notes"}));
    let got = ask(
        json!({"type": "notes_set", "sub": "main", "session": "other", "text": "typed for other"}),
    );
    assert_eq!(
        (got[0]["type"].clone(), got[0]["code"].clone()),
        (json!("error"), json!("wrong_session")),
        "{got:?}"
    );
    assert_eq!(
        ask(json!({"type": "notes_get", "sub": "main"}))[0]["text"],
        "s1's notes"
    );
}

#[test]
fn bookmarks_for_another_session_are_refused() {
    // review PAN-27: `marks_set` replaces every bookmark, so a list made in one session
    // must never land in the one `sub` follows when it arrives
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    ask(json!({"type": "marks_set", "sub": "main", "session": "s1", "turns": [1, 3]}));
    let got = ask(json!({
        "type": "marks_set", "sub": "main", "session": "other",
        "marks": [{"turn": 2, "label": "made elsewhere"}]
    }));
    assert_eq!(
        (got[0]["type"].clone(), got[0]["code"].clone()),
        (json!("error"), json!("wrong_session")),
        "{got:?}"
    );
    assert_eq!(
        ask(json!({"type": "marks_get", "sub": "main"}))[0]["turns"],
        json!([1, 3])
    );
}

#[test]
fn requests_read_and_write_the_store() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    let got =
        ask(json!({"type": "notes_set", "sub": "main", "session": "s1", "text": "remember this"}));
    assert_eq!(
        (got[0]["type"].clone(), got[0]["text"].clone()),
        (json!("notes"), json!("remember this"))
    );
    assert_eq!(
        ask(json!({"type": "notes_get", "sub": "main"}))[0]["text"],
        "remember this"
    );
    assert_eq!(
        ask(json!({"type": "marks_set", "sub": "main", "session": "s1", "turns": [3, 1]}))[0]["turns"],
        json!([1, 3])
    );
    let tree = json!({"split": "right", "size": 0.5, "first": {"view": "commands"}, "second": {"view": "diffs"}});
    assert_eq!(
        ask(json!({"type": "layout_put", "name": "last", "tree": tree}))[0]["tree"],
        tree
    );
    assert_eq!(
        ask(json!({"type": "layouts_list"}))[0]["names"],
        json!(["last"])
    );
    assert_eq!(
        ask(json!({"type": "settings_put", "values": {"theme": "dark"}}))[0]["values"]["theme"],
        "dark"
    );
    let sessions = ask(json!({"type": "sessions"}));
    assert_eq!(
        sessions[0]["rows"][0]["id"], "s1",
        "the recorder archived and indexed it"
    );
    assert_eq!(
        ask(json!({"type": "search", "query": "pytest"}))[0]["hits"][0]["kind"],
        "commands"
    );
    // the session's own changes are left out: only other sessions are history
    let history =
        ask(json!({"type": "file_history", "sub": "main", "path": "/Users/dev/demo/hello.py"}));
    assert_eq!(
        (
            history[0]["type"].clone(),
            history[0]["path"].clone(),
            history[0]["rows"].clone()
        ),
        (
            json!("file_history"),
            json!("/Users/dev/demo/hello.py"),
            json!([])
        )
    );
    let export = ask(json!({"type": "export", "session": "s1", "format": "md"}));
    assert!(
        export[0]["content"]
            .as_str()
            .unwrap()
            .contains("Fix the greeting")
    );
    assert_eq!(
        ask(json!({"type": "teleport"})),
        Vec::<Value>::new(),
        "unknown frames are ignored"
    );
    assert_eq!(
        ask(json!({"type": "shell", "action": "rm -rf"}))[0]["code"],
        "bad_shell"
    );
}

#[test]
fn without_recording_settings_and_layouts_still_work() {
    // review.md B.2: recording is the archive and the index (PLAN 12), not the settings
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    let put = ask(json!({"type": "settings_put", "values": {"theme": "light"}}));
    assert_eq!(put[0]["values"]["theme"], "light");
    let got = ask(json!({"type": "settings_get"}));
    assert_eq!(
        (got[0]["type"].clone(), got[0]["values"]["theme"].clone()),
        (json!("settings"), json!("light"))
    );
    let tree = json!({"view": "commands"});
    ask(json!({"type": "layout_put", "name": "last", "tree": tree}));
    let layout = ask(json!({"type": "layout_get", "name": "last"}));
    assert_eq!(layout[0]["tree"], tree);
    let notes = ask(json!({"type": "notes_set", "sub": "main", "session": "s1", "text": "kept"}));
    assert_eq!(notes[0]["text"], "kept");
    // and still nothing is archived
    hub.tick();
    let archive = s.dirs.app.join("archive");
    let archived = std::fs::read_dir(&archive)
        .map(|d| d.flatten().count())
        .unwrap_or(0);
    assert_eq!(archived, 0, "recording off archives nothing");
}

#[test]
fn system_samples_only_while_asked() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    assert!(!types(&drain(&rx)).contains(&"system".to_string()));
    hub.receive(id, r#"{"type": "system_on", "sub": "main"}"#);
    hub.tick();
    let frames = drain(&rx);
    let sample = frames
        .iter()
        .find(|f| f["type"] == "system")
        .expect("a sample");
    assert!(sample["sample"]["cpu_per_core"].is_array());
    hub.receive(id, r#"{"type": "system_off", "sub": "main"}"#);
    hub.tick();
    assert!(!types(&drain(&rx)).contains(&"system".to_string()));
    let _ = ServerFrame::Pong;
}

#[test]
fn git_is_read_for_a_new_session_and_after_tool_results_only() {
    let s = setup();
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(&s.project)
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q", "-b", "trunk"]);
    std::fs::write(s.project.join("a.txt"), "x\n").unwrap();
    // the session's folder is the repository
    let text = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let cwd = in_json(&s.project);
    let log = s.logs().join("s1.jsonl");
    std::fs::write(&log, text.replace("/Users/dev/demo", &cwd)).unwrap();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let t0 = Instant::now();
    let git_frames = |frames: &[Value]| -> Vec<Value> {
        frames
            .iter()
            .filter(|f| f["type"] == "state" && f["slice"] == "git" && f["delta"].is_object())
            .cloned()
            .collect()
    };
    // git runs on a worker (review PRO-6): its frame comes on a later tick
    let until_read = |at: Instant| {
        let mut got = Vec::new();
        wait_until(
            || {
                hub.tick_at(at);
                got.extend(git_frames(&drain(&rx)));
                !got.is_empty()
            },
            Duration::from_secs(10),
            "git's frame",
        );
        got
    };
    let first = until_read(t0);
    assert_eq!(first.len(), 1, "read once for the new session");
    assert_eq!(first[0]["delta"]["value"]["branch"], "trunk");
    let path = first[0]["delta"]["value"]["dirty"][0]["path"]
        .as_str()
        .unwrap();
    assert!(path.ends_with("/a.txt"), "{path}");
    // nothing happened: git is not run again
    hub.tick_at(t0 + Duration::from_secs(10));
    assert!(git_frames(&drain(&rx)).is_empty());
    // a tool result: read again (at most every GIT_EVERY)
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "g1", "name": "Bash", "input": {"command": "touch b.txt"}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "g1", "content": ""}]}});
    std::fs::write(s.project.join("b.txt"), "").unwrap();
    append(&log, format!("{call}\n{result}\n").as_bytes());
    let again = until_read(t0 + Duration::from_secs(20));
    assert_eq!(again.len(), 1);
    assert_eq!(
        again[0]["delta"]["value"]["dirty"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn an_archived_session_replays_at_its_pace_times_the_speed() {
    let s = setup();
    // mixed.jsonl spans 26 s of log time; at 100x that is about a quarter of a second
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (live, live_rx) = hub.connect();
    subscribe(&hub, live, "main");
    hub.tick(); // the recorder archives s1
    let live_frames = drain(&live_rx);
    let snapshot = live_frames
        .iter()
        .find(|f| f["type"] == "snapshot")
        .unwrap();
    let all = snapshot["events"].as_array().unwrap().len();
    let (id, rx) = hub.connect();
    drain(&rx); // welcome
    hub.receive(id, r#"{"type": "replay", "session": "../s1", "speed": 1}"#);
    assert_eq!(drain(&rx)[0]["code"], "no_archive");
    hub.receive(id, r#"{"type": "replay", "session": "s1", "speed": 100}"#);
    let greeting = drain(&rx);
    assert_eq!(greeting[0]["type"], "session");
    assert_eq!(greeting[0]["sub"], "main");
    let first = greeting[1]["events"].as_array().unwrap().len();
    assert!(first < all, "only the first lines at once ({first})");
    let mut seen = first;
    wait_until(
        || {
            hub.tick();
            for f in drain(&rx) {
                if f["type"] == "events" {
                    seen += f["events"].as_array().unwrap().len();
                }
            }
            seen >= all
        },
        Duration::from_secs(5),
        "the rest of the replay",
    );
    let states: Vec<Value> = greeting
        .iter()
        .filter(|f| f["type"] == "replay_state")
        .cloned()
        .collect();
    assert_eq!(states.len(), 1);
    assert_eq!(
        (states[0]["speed"].clone(), states[0]["paused"].clone()),
        (json!(100.0), json!(false))
    );
    // the live client is not moved, and the replay is not archived again
    hub.tick();
    assert!(drain(&live_rx).iter().all(|f| f["type"] != "session"));
}

#[test]
fn the_project_folder_is_listed_and_read_inside_only() {
    let s = setup();
    std::fs::write(s.project.join("a.txt"), "hello\n").unwrap();
    let text = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let log = s.logs().join("s1.jsonl");
    std::fs::write(&log, text.replace("/Users/dev/demo", &in_json(&s.project))).unwrap();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    let list = ask(json!({"type": "project_files", "sub": "main"}));
    assert_eq!(list[0]["type"], "project_files");
    let paths: Vec<&str> = list[0]["paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert_eq!(paths.len(), 1);
    assert!(paths[0].ends_with("/a.txt"));
    let file = ask(json!({"type": "file_read", "sub": "main", "path": paths[0]}));
    assert_eq!(
        (file[0]["type"].clone(), file[0]["content"].clone()),
        (json!("file"), json!("hello\n"))
    );
    // the session log lies outside the project folder: not read
    let log = log.to_string_lossy();
    let out = ask(json!({"type": "file_read", "sub": "main", "path": log}));
    assert_eq!(out[0]["content"], Value::Null);
    assert_eq!(out[0]["note"], "outside the project folder: not read");
}

#[test]
fn recording_can_be_switched_while_running() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let archived = s.dirs.app.join("archive/s1.jsonl");
    assert!(!archived.exists());
    hub.set_recording(true);
    assert!(hub.recording());
    // the recorder takes the archive over on a worker (review STO-6), then copies
    wait_until(
        || {
            hub.tick();
            archived.exists()
        },
        Duration::from_secs(10),
        "the followed session archived once recording is on",
    );
    hub.set_recording(false);
    assert!(!hub.recording());
}

#[test]
fn bookmarks_keep_their_line_and_label() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    hub.receive(
        id,
        &json!({"type": "marks_set", "sub": "main", "session": "s1", "marks": [
            {"turn": 3, "line": 42, "label": "$ sed -i '' 's/hello/hi/' hello.py"},
            {"turn": 1}
        ]})
        .to_string(),
    );
    let got = drain(&rx);
    assert_eq!(got[0]["turns"], json!([1, 3]));
    assert_eq!(
        got[0]["marks"],
        json!([
            {"turn": 1, "line": null, "label": ""},
            {"turn": 3, "line": 42, "label": "$ sed -i '' 's/hello/hi/' hello.py"}
        ])
    );
    // the plain turns form still works and replaces the turns without a line
    hub.receive(
        id,
        r#"{"type": "marks_set", "sub": "main", "session": "s1", "turns": [2]}"#,
    );
    assert_eq!(drain(&rx)[0]["turns"], json!([2, 3]));
}

#[test]
fn a_replay_pauses_and_resumes() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (live, live_rx) = hub.connect();
    subscribe(&hub, live, "main");
    hub.tick();
    drain(&live_rx);
    let (id, rx) = hub.connect();
    hub.receive(id, r#"{"type": "replay", "session": "s1", "speed": 1}"#);
    drain(&rx);
    hub.receive(
        id,
        r#"{"type": "replay_pause", "sub": "main", "paused": true}"#,
    );
    let paused = drain(&rx);
    assert_eq!(
        (paused[0]["type"].clone(), paused[0]["paused"].clone()),
        (json!("replay_state"), json!(true))
    );
    // paused: nothing more comes, however long it waits (1x would give the next line in 1 s)
    hub.tick_at(Instant::now() + Duration::from_secs(5));
    assert!(drain(&rx).iter().all(|f| f["type"] != "events"));
    hub.receive(
        id,
        r#"{"type": "replay_pause", "sub": "main", "paused": false}"#,
    );
    assert_eq!(drain(&rx)[0]["paused"], false);
}

#[test]
fn a_task_output_is_read_from_the_file_its_log_line_named() {
    let s = setup();
    let out = s.project.join("bg1.output");
    std::fs::write(&out, "compiling\nlinking\n").unwrap();
    let text = std::fs::read_to_string(fixtures().join("web.jsonl")).unwrap();
    let path = s.logs().join("w1.jsonl");
    std::fs::write(&path, text.replace("/tmp/demo/bg1.output", &in_json(&out))).unwrap();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "main", "session": path, "history": "all"}).to_string(),
    );
    hub.tick();
    drain(&rx);
    hub.receive(
        id,
        r#"{"type": "task_output", "sub": "main", "task_id": "bg1"}"#,
    );
    let got = drain(&rx);
    assert_eq!(
        (
            got[0]["type"].clone(),
            got[0]["lines"].clone(),
            got[0]["note"].clone()
        ),
        (
            json!("task_output"),
            json!(["compiling", "linking"]),
            json!("")
        )
    );
    // a task that is not this session's: no answer (no file is read for it)
    hub.receive(
        id,
        r#"{"type": "task_output", "sub": "main", "task_id": "../etc"}"#,
    );
    assert!(drain(&rx).is_empty());
}

#[test]
fn a_change_from_an_archived_session_is_rebuilt_for_the_history_pane() {
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick(); // archives s1
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    let got = ask(
        json!({"type": "file_change", "sub": "main", "session": "s1",
        "call_id": "toolu_edit1", "path": "/Users/dev/demo/hello.py"}),
    );
    assert_eq!(got[0]["note"], "");
    assert_eq!(got[0]["files"][0]["added"], 1);
    assert_eq!(got[0]["files"][0]["hunks"][0]["lines"][1], "-print('helo')");
    let gone = ask(
        json!({"type": "file_change", "sub": "main", "session": "nope",
        "call_id": "x", "path": "/a"}),
    );
    assert_eq!(
        gone[0]["note"],
        "the session's log is gone; only the index remembers this change"
    );
    let escape = ask(
        json!({"type": "file_change", "sub": "main", "session": "../s1",
        "call_id": "toolu_edit1", "path": "/Users/dev/demo/hello.py"}),
    );
    assert_eq!(escape[0]["files"], json!([]));
}

/// A shell that keeps the notifications it was asked to show, the page actions, the
/// webhook alerts and the tray states.
#[derive(Default)]
struct Notes(
    Mutex<Vec<(String, String, String)>>,
    Mutex<Vec<(String, ccboard_core::shell::PageOp)>>,
    Mutex<Vec<ccboard_core::shell::Alert>>,
    Mutex<Vec<ccboard_core::shell::TrayInfo>>,
    Mutex<Vec<String>>,
    Mutex<Vec<bool>>,
);

impl Shell for Notes {
    fn notify(&self, title: &str, body: &str, session: &str, _turn: u32) {
        self.0
            .lock()
            .unwrap()
            .push((title.into(), body.into(), session.into()));
    }
    fn open_url(&self, url: &str) {
        self.4.lock().unwrap().push(url.into());
    }
    fn set_tray(&self, info: &ccboard_core::shell::TrayInfo) {
        self.3.lock().unwrap().push(info.clone());
    }
    fn save_file(&self, _name: &str, _content: &[u8]) -> std::io::Result<Option<PathBuf>> {
        Ok(None)
    }
    fn page(&self, id: &str, op: ccboard_core::shell::PageOp) {
        self.1.lock().unwrap().push((id.into(), op));
    }
    fn alert(&self, alert: &ccboard_core::shell::Alert) {
        self.2.lock().unwrap().push(alert.clone());
    }
    fn launch_at_login(&self, on: bool) {
        self.5.lock().unwrap().push(on);
    }
}

#[test]
fn the_launch_at_login_setting_reaches_the_shell() {
    // review BRD-2: the settings screen stored `launch_at_login` and nothing acted on it
    let s = setup();
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    let (id, rx) = hub.connect();
    drain(&rx);
    for values in [
        json!({"launch_at_login": true}),
        json!({"theme": "dark"}),
        json!({"launch_at_login": null}),
    ] {
        hub.receive(
            id,
            &json!({"type": "settings_put", "values": values}).to_string(),
        );
    }
    assert_eq!(
        *notes.5.lock().unwrap(),
        [true, false],
        "on, then back to its default (off); another setting says nothing"
    );
}

#[test]
fn page_actions_reach_the_shell_and_bad_ones_are_refused() {
    use ccboard_core::shell::PageOp;
    let s = setup();
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    let (id, rx) = hub.connect();
    drain(&rx); // the welcome
    let send = |args: Value| {
        hub.receive(
            id,
            &json!({"type": "shell", "action": "page", "args": args}).to_string(),
        );
        drain(&rx)
    };
    let show = json!({"id": "p1", "op": "show", "url": "https://www.youtube.com/embed/x",
        "x": 10, "y": 20, "w": 300, "h": 200});
    assert_eq!(send(show)[0]["type"], "pong");
    assert_eq!(send(json!({"id": "p1", "op": "back"}))[0]["type"], "pong");
    for bad in [
        json!({"id": "p1", "op": "show", "url": "file:///etc/passwd", "x": 0, "y": 0, "w": 1, "h": 1}),
        json!({"id": "../x", "op": "close"}),
        json!({"id": "p1", "op": "eval"}),
        json!({"id": "p1", "op": "show", "url": "https://a.b"}),
    ] {
        assert_eq!(send(bad)[0]["code"], "bad_shell");
    }
    // review.md B.10: notifications are the hub's alone; a client cannot post text
    hub.receive(
        id,
        &json!({"type": "shell", "action": "notify",
            "args": {"title": "Anything", "body": "any text", "session": "s1"}})
        .to_string(),
    );
    assert_eq!(drain(&rx)[0]["code"], "bad_shell");
    assert!(notes.0.lock().unwrap().is_empty(), "nothing was shown");
    let got = notes.1.lock().unwrap().clone();
    assert_eq!(
        got,
        [
            (
                "p1".to_string(),
                PageOp::Show {
                    url: "https://www.youtube.com/embed/x".into(),
                    x: 10.0,
                    y: 20.0,
                    w: 300.0,
                    h: 200.0
                }
            ),
            ("p1".to_string(), PageOp::Back)
        ]
    );
}

#[test]
fn a_fast_dangerous_command_without_a_prompt_notifies() {
    // review.md B.17: in auto mode Claude Code runs it without asking; the call and its
    // result reach the hub in one poll, and the finding comes after them
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    std::fs::write(
        s.dirs.claude.join("sessions/1.json"),
        json!({"pid": std::process::id(), "sessionId": "s1", "status": "busy"}).to_string(),
    )
    .unwrap();
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    hub.tick();
    drain(&rx);
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "fast1", "name": "Bash", "input": {"command": "rm -rf ~/secret-project"}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "fast1", "content": ""}]}});
    append(&log, format!("{call}\n{result}\n").as_bytes());
    hub.tick();
    let got = notes.0.lock().unwrap().clone();
    assert_eq!(
        got,
        [(
            "ccboard found something".to_string(),
            "A dangerous command (errors pane)".to_string(),
            "s1".to_string()
        )]
    );
    // once per call
    hub.tick();
    assert_eq!(notes.0.lock().unwrap().len(), 1);
}

#[test]
fn a_prompt_seen_before_its_dangerous_call_is_announced_before_the_approval() {
    // owner's note 6: Claude Code's status file says "permission prompt" a moment before
    // the call's line reaches the log; the danger must still be said before approving,
    // not after the command ran
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    let touches = std::cell::Cell::new(0.0);
    let live = |status: &str, waiting: Option<&str>| {
        let mut v = json!({"pid": std::process::id(), "sessionId": "s1", "status": status});
        if let Some(w) = waiting {
            v["waitingFor"] = json!(w);
        }
        std::fs::write(s.dirs.claude.join("sessions/1.json"), v.to_string()).unwrap();
        let wake = s.dirs.app.join("wake");
        std::fs::write(&wake, b"").unwrap();
        touches.set(touches.get() + 1.0);
        common::set_mtime(&wake, 1_800_000_000.0 + touches.get());
    };
    let (id, rx) = hub.connect();
    live("busy", None);
    subscribe(&hub, id, "main");
    hub.tick();
    hub.tick();
    drain(&rx);
    // the prompt first: the call is not in the log yet
    live("waiting", Some("permission prompt"));
    hub.tick();
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "race1", "name": "Bash", "input": {"command": "rm -rf ~/secret-project"}}]}});
    append(&log, format!("{call}\n").as_bytes());
    hub.tick();
    let danger = (
        "Claude needs your approval".to_string(),
        "Needs approval · a dangerous command (commands pane)".to_string(),
        "s1".to_string(),
    );
    assert!(
        notes.0.lock().unwrap().contains(&danger),
        "said before the result: {:?}",
        notes.0.lock().unwrap()
    );
    // approved, it runs: nothing more about it
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "race1", "content": "done"}]}});
    append(&log, format!("{result}\n").as_bytes());
    live("busy", None);
    hub.tick();
    hub.tick();
    let got = notes.0.lock().unwrap().clone();
    let dangers = got
        .iter()
        .filter(|(_, b, _)| b.contains("dangerous"))
        .count();
    assert_eq!(dangers, 1, "once in all: {got:?}");
}

#[test]
fn notifications_once_per_event_with_no_session_content() {
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: true,
        forced_off: false,
        shell: notes.clone(),
    });
    // each touch of the wake file a time of its own, set: never the clock's (review FOL-19)
    let touches = std::cell::Cell::new(0.0);
    let live = |status: &str, waiting: Option<&str>| {
        let mut v = json!({"pid": std::process::id(), "sessionId": "s1", "status": status});
        if let Some(w) = waiting {
            v["waitingFor"] = json!(w);
        }
        std::fs::write(s.dirs.claude.join("sessions/1.json"), v.to_string()).unwrap();
        // the follower reads Claude Code's state at most once a second unless woken
        let wake = s.dirs.app.join("wake");
        std::fs::write(&wake, b"").unwrap();
        touches.set(touches.get() + 1.0);
        common::set_mtime(&wake, 1_800_000_000.0 + touches.get());
    };
    let (id, rx) = hub.connect();
    // a webhook too (step 6.2): the same events, the state only
    hub.receive(
        id,
        &json!({"type": "settings_put", "values": {"webhook_url": "https://hooks.example.com/x"}})
            .to_string(),
    );
    live("busy", None);
    subscribe(&hub, id, "main");
    hub.tick();
    hub.tick();
    drain(&rx);
    assert!(
        notes.0.lock().unwrap().is_empty(),
        "nothing for what the log held before"
    );
    // a dangerous command, then the permission prompt for it: one notification
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "live1", "name": "Bash", "input": {"command": "rm -rf ~/secret-project"}}]}});
    append(&log, format!("{call}\n").as_bytes());
    hub.tick();
    assert!(
        notes.0.lock().unwrap().is_empty(),
        "held while it may still ask"
    );
    live("waiting", Some("permission prompt"));
    hub.tick();
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "live1", "content": "done"}]}});
    append(&log, format!("{result}\n").as_bytes());
    live("busy", None);
    hub.tick();
    live("idle", None);
    hub.tick();
    let got = notes.0.lock().unwrap().clone();
    assert_eq!(
        got,
        [
            (
                "Claude needs your approval".to_string(),
                "Needs approval · a dangerous command (commands pane)".to_string(),
                "s1".to_string()
            ),
            (
                "Claude finished".into(),
                "Your turn (messages pane)".into(),
                "s1".into()
            ),
        ]
    );
    for (title, body, _) in &got {
        assert!(!title.contains("rm") && !body.contains("secret-project"));
    }
    // a setting turns a kind off
    hub.receive(
        id,
        &json!({"type": "settings_put", "values": {"notify.finished": false}}).to_string(),
    );
    // a new turn, so a "finished" would be due (one per turn)
    let prompt = json!({"type": "user", "message": {"content": "one more thing"}});
    append(&log, format!("{prompt}\n").as_bytes());
    live("busy", None);
    hub.tick();
    let answer = json!({"type": "assistant", "message": {"stop_reason": "end_turn", "content": [{"type": "text", "text": "Done."}]}});
    append(&log, format!("{answer}\n").as_bytes());
    live("idle", None);
    hub.tick();
    assert_eq!(notes.0.lock().unwrap().len(), 2, "notify.finished is off");
    let alerts: Vec<(&str, String, Option<&str>)> = notes
        .2
        .lock()
        .unwrap()
        .iter()
        .map(|a| (a.event, a.state.clone(), a.kind))
        .collect();
    assert_eq!(
        alerts,
        [
            ("approval", "needs_approval".to_string(), None),
            ("finished", "your_turn".into(), None),
            ("finished", "your_turn".into(), None), // the webhook still gets it
        ]
    );
    assert!(
        notes
            .2
            .lock()
            .unwrap()
            .iter()
            .all(|a| a.session == "s1" && a.url == "https://hooks.example.com/x")
    );
}

#[test]
fn user_panes_are_listed_and_query_needs_the_accepted_permission() {
    let s = setup();
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    drain(&rx);
    let ask = |frame: Value| {
        hub.receive(id, &frame.to_string());
        drain(&rx)
    };
    let folder = s.project.join("pane");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>x</p>").unwrap();
    let install = |id: &str, query: bool| {
        std::fs::write(
            folder.join("manifest.json"),
            json!({"id": id, "title": id, "permissions": {"query": true}}).to_string(),
        )
        .unwrap();
        let accepted = ccboard_core::panes::Accepted {
            query,
            network: vec![],
        };
        ccboard_core::panes::install(&s.dirs.app, &folder, &accepted).unwrap();
    };
    install("asks", false);
    install("trusted", true);
    let listed = ask(json!({"type": "panes"}));
    assert_eq!(listed[0]["panes"][1]["manifest"]["id"], "trusted");
    assert_eq!(listed[0]["panes"][1]["accepted"]["query"], true);
    let query = |pane: &str| {
        ask(json!({"type": "query", "pane": pane, "req": 3, "sql": "SELECT 1 + 1 AS two"}))
            .remove(0)
    };
    for refused in ["asks", "nobody", "../trusted"] {
        let r = query(refused);
        assert_eq!(
            r["error"],
            "this pane may not query the database (permissions.query)"
        );
        assert_eq!(r["result"], Value::Null);
    }
    let ok = query("trusted");
    assert_eq!((ok["req"].clone(), ok.get("error")), (json!(3), None));
    assert_eq!(ok["result"]["rows"], json!([[2]]));
    let write =
        ask(json!({"type": "query", "pane": "trusted", "req": 4, "sql": "DELETE FROM settings"}));
    assert!(
        write[0]["error"].as_str().unwrap().contains("read"),
        "{}",
        write[0]
    );
    // a pane's settings: 64 KB at most
    let big =
        ask(json!({"type": "settings_put", "values": {"pane:trusted": {"x": "y".repeat(70_000)}}}));
    assert_eq!(big[0]["code"], "too_big");
}

#[test]
fn a_replay_never_moves_the_tray() {
    // review 2026-11-30: the tray icon is the live session's; an archived session played
    // back used to flip it (its status is inferred from the old log)
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: true,
        forced_off: false,
        shell: notes.clone(),
    });
    let (live, live_rx) = hub.connect();
    subscribe(&hub, live, "main");
    hub.tick(); // the recorder archives s1
    drain(&live_rx);
    let before = notes.3.lock().unwrap().len();
    assert!(before >= 1, "the live session sets the tray");
    let (id, rx) = hub.connect();
    hub.receive(id, r#"{"type": "replay", "session": "s1", "speed": 0}"#);
    hub.tick();
    hub.tick();
    let frames = drain(&rx);
    assert!(
        frames.iter().any(|f| f["type"] == "status"),
        "the replay's subscriber still gets its status"
    );
    assert_eq!(
        notes.3.lock().unwrap().len(),
        before,
        "the tray did not move"
    );
}

#[test]
fn only_the_newest_live_session_moves_the_tray() {
    // review.md B.11: two boards on two projects; the tray follows the session whose log
    // changed last, and the other one's state changes do not reach it
    let s = setup();
    let older = s.log("mixed.jsonl", "s1");
    let other = s.project.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let logs = s.dirs.claude.join("projects").join(encode_project(&other));
    std::fs::create_dir_all(&logs).unwrap();
    let newer = logs.join("s2.jsonl");
    std::fs::write(
        &newer,
        std::fs::read(fixtures().join("mixed.jsonl")).unwrap(),
    )
    .unwrap();
    set_mtime(&older, 1_700_000_000.0);
    set_mtime(&newer, 1_700_000_100.0);
    let live = |n: u32, id: &str, status: &str| {
        std::fs::write(
            s.dirs.claude.join(format!("sessions/{n}.json")),
            json!({"pid": std::process::id(), "sessionId": id, "status": status}).to_string(),
        )
        .unwrap();
    };
    live(1, "s1", "busy");
    live(2, "s2", "idle");
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    let (a, arx) = hub.connect();
    subscribe(&hub, a, "main");
    let (b, brx) = hub.connect();
    hub.receive(
        b,
        &json!({"type": "subscribe", "sub": "main", "project": other, "history": "all"})
            .to_string(),
    );
    // wait until a board gets a status frame with this state
    let seen = |rx: &Receiver<String>, state: &str| {
        let state = state.to_string();
        let mut got = false;
        wait_until(
            || {
                hub.tick();
                got |= drain(rx)
                    .iter()
                    .any(|f| f["type"] == "status" && f["state"] == state.as_str());
                got
            },
            Duration::from_secs(5),
            &state,
        );
    };
    seen(&arx, "working");
    seen(&brx, "your_turn");
    let tray = || notes.3.lock().unwrap().last().map(|t| t.state);
    assert_eq!(tray(), Some(LiveState::YourTurn));
    // the older session changes state: the tray does not move
    let before = notes.3.lock().unwrap().len();
    live(1, "s1", "idle");
    seen(&arx, "your_turn");
    live(1, "s1", "busy");
    seen(&arx, "working");
    let after = notes.3.lock().unwrap()[before..].to_vec();
    assert!(
        after.iter().all(|t| t.state == LiveState::YourTurn),
        "{after:?}"
    );
    // the newer one does
    live(2, "s2", "busy");
    seen(&brx, "working");
    assert_eq!(tray(), Some(LiveState::Working));
}

#[test]
fn the_tray_gets_a_glance_without_content() {
    // phase 9.2c: state, since, the project folder's name, the turn, and what Claude
    // waits for (a question's option count); never a command or a question's text
    use ccboard_core::shell::{TrayInfo, Waiting};
    let s = setup();
    let log = s.logs().join("s1.jsonl");
    let prompt = json!({"type": "user", "cwd": "/Users/dev/demo", "message": {"role": "user", "content": "pick one"}});
    let ask = json!({"type": "assistant", "cwd": "/Users/dev/demo", "message": {"content": [{"type": "tool_use", "id": "q1", "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Which runner?", "header": "Runner", "multiSelect": false,
            "options": [{"label": "pytest"}, {"label": "unittest"}, {"label": "nose"}]}]}}]}});
    std::fs::write(&log, format!("{prompt}\n{ask}\n")).unwrap();
    std::fs::write(
        s.dirs.claude.join("sessions/1.json"),
        json!({"pid": std::process::id(), "sessionId": "s1", "status": "waiting",
            "waitingFor": "question", "statusUpdatedAt": 1_700_000_000_000_i64})
        .to_string(),
    )
    .unwrap();
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    wait_until(
        || {
            hub.tick();
            drain(&rx);
            notes
                .3
                .lock()
                .unwrap()
                .last()
                .is_some_and(|t| t.state == LiveState::NeedsInput)
        },
        Duration::from_secs(5),
        "needs input in the tray",
    );
    let got = notes.3.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        got,
        TrayInfo {
            state: LiveState::NeedsInput,
            since: Some(1_700_000_000_000),
            project: "demo".into(),
            turn: 1,
            waiting: Some(Waiting::Question { options: 3 }),
        }
    );
    let text = format!("{got:?}");
    assert!(!text.contains("Which runner") && !text.contains("pytest"));
}

#[test]
fn a_command_approved_by_hand_is_counted_with_its_rule() {
    // phase 9.3b: a permission prompt for a Bash call, then its result without a
    // denial: the user approved it by hand; the approvals frame lists its allow rule
    let s = setup();
    let log = s.logs().join("s1.jsonl");
    let prompt = json!({"type": "user", "cwd": "/Users/dev/demo", "message": {"role": "user", "content": "test it"}});
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a1", "name": "Bash", "input": {"command": "npm test -- --watch=false"}}]}});
    std::fs::write(&log, format!("{prompt}\n{call}\n")).unwrap();
    let live = |status: &str, waiting: Option<&str>| {
        std::fs::write(
            s.dirs.claude.join("sessions/1.json"),
            json!({"pid": std::process::id(), "sessionId": "s1", "status": status,
                "waitingFor": waiting})
            .to_string(),
        )
        .unwrap();
    };
    live("waiting", Some("permission prompt"));
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let seen = |state: &str| {
        let mut got = false;
        wait_until(
            || {
                hub.tick();
                got |= drain(&rx)
                    .iter()
                    .any(|f| f["type"] == "status" && f["state"] == state);
                got
            },
            Duration::from_secs(5),
            state,
        );
    };
    seen("needs_approval");
    live("busy", None);
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "a1", "content": "4 passed"}]}});
    append(&log, format!("{result}\n").as_bytes());
    seen("working");
    hub.receive(
        id,
        &json!({"type": "approvals", "sub": "main", "days": 30}).to_string(),
    );
    let frames = drain(&rx);
    let reply = frames.iter().find(|f| f["type"] == "approvals").unwrap();
    assert_eq!(reply["sub"], "main");
    let rows = reply["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["rule"], "Bash(npm test:*)");
    assert_eq!(rows[0]["count"], 1);
    assert_eq!(rows[0]["example"], "npm test -- --watch=false");
    assert!(rows[0]["last"].as_f64().unwrap() > 0.0);
}

#[test]
fn open_url_takes_the_web_and_the_editors_only() {
    // phase 9.4b: "open in editor" needs the editors' schemes; nothing else, ever
    let s = setup();
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    let (id, rx) = hub.connect();
    drain(&rx);
    let open = |url: &str| {
        hub.receive(
            id,
            &json!({"type": "shell", "action": "open_url", "args": {"url": url}}).to_string(),
        );
        drain(&rx)[0]["type"].as_str().unwrap().to_string()
    };
    let good = [
        "https://example.com/",
        "http://localhost:3000/",
        "vscode://file/Users/dev/my%20demo/a.py:12",
        "vscode-insiders://file/a.py:1",
        "cursor://file/a.py:1",
        "zed://file/a.py:1",
        "jetbrains://idea/navigate/reference?project=demo&path=a.py:1",
    ];
    for url in good {
        assert_eq!(open(url), "pong", "{url}");
    }
    for url in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "vscode:",
        "ssh://host",
        "",
    ] {
        assert_eq!(open(url), "error", "{url}");
    }
    assert_eq!(*notes.4.lock().unwrap(), good);
}

#[test]
fn a_pane_in_development_is_listed_and_reloaded() {
    let s = setup();
    let hub = s.hub(true); // a database: the pane's query has something to read
    let (id, rx) = hub.connect();
    drain(&rx);
    let folder = s.project.join("dev-pane");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>x</p>").unwrap();
    std::fs::write(
        folder.join("manifest.json"),
        json!({"id": "mine", "title": "Mine", "permissions": {"query": true}}).to_string(),
    )
    .unwrap();
    hub.set_dev_pane(Some(folder.clone()));
    assert_eq!(hub.dev_pane(), Some(folder));
    hub.receive(id, &json!({"type": "panes"}).to_string());
    let listed = drain(&rx);
    assert_eq!(listed[0]["panes"][0]["manifest"]["id"], "mine");
    assert_eq!(
        listed[0]["panes"][0]["accepted"]["query"], true,
        "what it asks for is allowed while it is being written"
    );
    hub.pane_changed("mine");
    assert_eq!(drain(&rx), [json!({"type": "pane_reload", "id": "mine"})]);
    // review 2026-11-30: its query was refused because only installed panes were checked
    hub.receive(
        id,
        &json!({"type": "query", "pane": "mine", "req": 1, "sql": "SELECT 1 + 1 AS two"})
            .to_string(),
    );
    let answer = drain(&rx).remove(0);
    assert_eq!(
        (answer.get("error"), answer["result"]["rows"].clone()),
        (None, json!([[2]]))
    );
}

#[test]
fn the_archive_is_swept_with_the_retention_settings() {
    // review.md B.4: archive_days and archive_max_mb were saved and never read
    let s = setup();
    let archive = s.dirs.app.join("archive");
    std::fs::create_dir_all(&archive).unwrap();
    let now = ccboard_core::paths::now_secs();
    let old = archive.join("old-session.jsonl");
    let recent = archive.join("recent-session.jsonl");
    for (path, age_days) in [(&old, 100.0), (&recent, 3.0)] {
        std::fs::copy(fixtures().join("mixed.jsonl"), path).unwrap();
        set_mtime(path, now - age_days * 86_400.0); // explicit ages, never the copy's mtime
    }
    let hub = s.hub(true);
    {
        let db = ccboard_core::store::db::open(&ccboard_core::store::db_path(&s.dirs.app)).unwrap();
        ccboard_core::store::notes::notes_set(&db, "old-session", "keep me").unwrap();
    }
    let (id, rx) = hub.connect();
    drain(&rx);
    hub.receive(
        id,
        &json!({"type": "settings_put", "values": {"archive_days": 90}}).to_string(),
    );
    let t0 = Instant::now();
    hub.tick_at(t0); // the first tick only schedules the sweep
    assert!(old.exists(), "nothing at start: starting stays fast");
    hub.tick_at(t0 + CLEAN_FIRST + Duration::from_secs(1));
    assert!(!old.exists(), "older than archive_days: removed");
    assert!(recent.exists(), "inside the limit: kept");
    let db = ccboard_core::store::db::open(&ccboard_core::store::db_path(&s.dirs.app)).unwrap();
    assert_eq!(
        ccboard_core::store::notes::notes_get(&db, "old-session").unwrap(),
        "keep me",
        "notes stay"
    );
    // that long a tick dropped the silent client: a board connects again (review PRO-11)
    let (id, _rx) = hub.connect();
    // 0 means no limit; the size limit then decides (the default 2,000 MB keeps it)
    hub.receive(
        id,
        &json!({"type": "settings_put", "values": {"archive_days": 0}}).to_string(),
    );
    set_mtime(&recent, now - 500.0 * 86_400.0);
    assert_eq!(hub.clean_now(), 0, "no day limit, under the size limit");
    // and with recording off nothing is swept
    hub.receive(
        id,
        &json!({"type": "settings_put", "values": {"archive_days": 30}}).to_string(),
    );
    hub.set_recording(false);
    assert_eq!(hub.clean_now(), 0);
    assert!(recent.exists());
    hub.set_recording(true);
    assert_eq!(hub.clean_now(), 1);
}

#[test]
fn the_first_page_is_the_newest_events_and_says_how_many_came_before() {
    // 9.7b: a subscription gets the newest FIRST_PAGE events, not the whole ring; the last
    // snapshot chunk says how many older ones were left out; history still answers
    use ccboard_core::protocol::hub::FIRST_PAGE;
    let prompt =
        |text: String| json!({"type": "user", "message": {"role": "user", "content": text}});
    let write = |s: &Setup, n: usize| {
        let data: String = (0..n)
            .map(|i| format!("{}\n", prompt(format!("p{i}"))))
            .collect();
        std::fs::write(s.logs().join("long.jsonl"), data).unwrap();
    };
    let snapshots = |frames: &[Value]| -> Vec<Value> {
        frames
            .iter()
            .filter(|f| f["type"] == "snapshot")
            .cloned()
            .collect()
    };
    let s = setup();
    write(&s, FIRST_PAGE + 300);
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let frames = drain(&rx);
    let chunks = snapshots(&frames);
    let events: Vec<&Value> = chunks
        .iter()
        .flat_map(|f| f["events"].as_array().unwrap())
        .collect();
    assert_eq!(events.len(), FIRST_PAGE);
    assert_eq!(events[0]["text"], "p300", "the newest, from the 301st on");
    assert_eq!(
        events.last().unwrap()["text"],
        format!("p{}", FIRST_PAGE + 299)
    );
    let (last, rest) = chunks.split_last().unwrap();
    assert_eq!(last["before"], 300);
    assert!(
        rest.iter().all(|f| f.get("before").is_none()),
        "only the last chunk"
    );
    // turn 1 is not on the page and still comes back
    hub.receive(
        id,
        &json!({"type": "history", "sub": "main", "turn": 1}).to_string(),
    );
    let frames = drain(&rx);
    assert_eq!(frames[0]["events"][0]["text"], "p0");
    // a short log: everything, before 0
    let s = setup();
    write(&s, 50);
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let chunks = snapshots(&drain(&rx));
    let n: usize = chunks
        .iter()
        .map(|f| f["events"].as_array().unwrap().len())
        .sum();
    assert_eq!(n, 50);
    assert_eq!(chunks.last().unwrap()["before"], 0);
}

#[test]
fn the_settings_screens_recording_acts_at_once() {
    // 3.6: recording off in the board's settings stops the archive now, not at the next
    // start; removing the setting (back to its default) turns it on again
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    assert!(hub.recording());
    let put = |values: Value| {
        hub.receive(
            id,
            &json!({"type": "settings_put", "values": values}).to_string(),
        );
    };
    put(json!({"recording": false}));
    assert!(!hub.recording());
    put(json!({"theme": "dark"}));
    assert!(!hub.recording(), "another setting leaves it as it is");
    put(json!({"recording": null}));
    assert!(hub.recording());
    // and the saved value is what the app and `ccboard serve` start with
    put(json!({"recording": false}));
    assert!(!ccboard_core::store::settings::recording(&s.dirs.app));
}

#[test]
fn a_setting_changed_from_the_tray_reaches_every_board() {
    // owner's check, 2026-12-03: Recording ticked in the tray left an open Settings screen
    // showing the old value; every client now gets the settings as they are
    let s = setup();
    let hub = s.hub(true);
    let (a, a_rx) = hub.connect();
    let (_, b_rx) = hub.connect();
    hub.receive(
        a,
        &json!({"type": "settings_put", "values": {"theme": "dark"}}).to_string(),
    );
    drain(&a_rx);
    drain(&b_rx);
    let settings_of = |frames: Vec<Value>| -> Vec<Value> {
        frames
            .into_iter()
            .filter(|f| f["type"] == "settings")
            .map(|f| f["values"].clone())
            .collect()
    };
    hub.put_settings(&[("recording".to_string(), json!(false))].into());
    for rx in [&a_rx, &b_rx] {
        assert_eq!(
            settings_of(drain(rx)),
            [json!({"recording": false, "theme": "dark"})]
        );
    }
    // Launch at login off is the default, which the table does not keep
    hub.put_settings(&[("launch_at_login".to_string(), json!(true))].into());
    assert_eq!(settings_of(drain(&b_rx))[0]["launch_at_login"], true);
    hub.put_settings(&[("launch_at_login".to_string(), Value::Null)].into());
    assert_eq!(
        settings_of(drain(&a_rx))
            .last()
            .unwrap()
            .get("launch_at_login"),
        None
    );
}

#[test]
fn every_running_session_is_reported_for_the_strip() {
    // 3.2: one row per running Claude Code session; the list goes to every client when it
    // changes, and to a new client right after welcome
    let s = setup();
    let hub = s.hub(false);
    let (_id, rx) = hub.connect();
    hub.tick();
    assert!(
        !types(&drain(&rx)).contains(&"live".to_string()),
        "none running: nothing sent"
    );
    let live = |n: u32, id: &str, cwd: &str, status: &str, started: u64| {
        std::fs::write(
            s.dirs.claude.join(format!("sessions/{n}.json")),
            json!({"pid": std::process::id(), "sessionId": id, "cwd": cwd,
                   "status": status, "startedAt": started})
            .to_string(),
        )
        .unwrap();
    };
    live(1, "older", "/work/api", "idle", 1_000);
    live(2, "newer", "/work/web", "busy", 2_000);
    // a dead process is not listed
    std::fs::write(
        s.dirs.claude.join("sessions/3.json"),
        json!({"pid": 999_999_999u64, "sessionId": "gone", "cwd": "/x", "status": "busy"})
            .to_string(),
    )
    .unwrap();
    hub.tick_at(Instant::now() + Duration::from_secs(2));
    let frames = drain(&rx);
    let live_frames: Vec<&Value> = frames.iter().filter(|f| f["type"] == "live").collect();
    assert_eq!(live_frames.len(), 1);
    let rows: Vec<(String, String, String)> = live_frames[0]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap().to_string(),
                r["cwd"].as_str().unwrap().to_string(),
                r["state"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("newer".into(), "/work/web".into(), "working".into()),
            ("older".into(), "/work/api".into(), "your_turn".into()),
        ]
    );
    // unchanged: nothing more
    hub.tick_at(Instant::now() + Duration::from_secs(4));
    assert!(!types(&drain(&rx)).contains(&"live".to_string()));
    // a change goes out again
    live(1, "older", "/work/api", "busy", 1_000);
    hub.tick_at(Instant::now() + Duration::from_secs(6));
    assert!(types(&drain(&rx)).contains(&"live".to_string()));
    // a board that connects now gets the list after welcome
    let (_, rx2) = hub.connect();
    assert_eq!(types(&drain(&rx2)), ["welcome", "live"]);
    // the last one ends: an empty list goes out, so the strip clears (review PRO-18)
    for n in [1, 2] {
        std::fs::remove_file(s.dirs.claude.join(format!("sessions/{n}.json"))).unwrap();
    }
    hub.tick_at(Instant::now() + Duration::from_secs(8));
    for rx in [&rx, &rx2] {
        let frames = drain(rx);
        let empty = frames
            .iter()
            .find(|f| f["type"] == "live")
            .expect("a live frame");
        assert_eq!(empty["sessions"], json!([]));
    }
}

#[test]
fn a_history_answer_larger_than_one_chunk_says_more_until_the_last() {
    // review 2026-12-02: the board gathered only the first chunk of a turn's history; now
    // every chunk but the last carries `more: true`
    use ccboard_core::protocol::hub::CHUNK_BYTES;
    let s = setup();
    let path = s.logs().join("big.jsonl");
    let prompt = json!({"type": "user", "message": {"role": "user", "content": "go"}});
    let big = "x".repeat(CHUNK_BYTES + CHUNK_BYTES / 5);
    let answer =
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": big}]}});
    let mut data = format!("{prompt}\n");
    for _ in 0..3 {
        data.push_str(&format!("{answer}\n"));
    }
    // a second turn, so turn 1 is a whole turn
    data.push_str(&format!(
        "{}\n",
        json!({"type": "user", "message": {"role": "user", "content": "next"}})
    ));
    std::fs::write(&path, data).unwrap();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    drain(&rx);
    hub.receive(
        id,
        &json!({"type": "history", "sub": "main", "turn": 1}).to_string(),
    );
    let frames = drain(&rx);
    assert!(frames.len() >= 3, "{} frames", frames.len());
    assert!(
        frames
            .iter()
            .all(|f| f["type"] == "events" && f["history"] == true)
    );
    let (last, rest) = frames.split_last().unwrap();
    assert!(
        rest.iter().all(|f| f["more"] == true),
        "every chunk but the last"
    );
    assert!(last.get("more").is_none(), "the last one says nothing");
    let n: usize = frames
        .iter()
        .map(|f| f["events"].as_array().unwrap().len())
        .sum();
    assert_eq!(n, 4, "the prompt and the three answers");
    // a one-chunk answer has no `more` either
    hub.receive(
        id,
        &json!({"type": "history", "sub": "main", "turn": 2}).to_string(),
    );
    let frames = drain(&rx);
    assert_eq!(frames.len(), 1);
    assert!(frames[0].get("more").is_none());
}

/// A log of `groups` (prompt, Bash call, result of `output` bytes), shaped like the fixtures.
fn big_log(path: &std::path::Path, groups: usize, output: usize) {
    use std::io::Write;
    let fixture = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let envelope: Value = serde_json::from_str(fixture.lines().next().unwrap()).unwrap();
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let out = "x".repeat(output);
    for g in 0..groups {
        let id = format!("toolu_{g}");
        let lines = [
            json!({"type": "user", "message": {"role": "user", "content": format!("prompt {g}")}}),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "make test"}}]}}),
            json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": out}]}}),
        ];
        for extra in lines {
            let mut line = envelope.clone();
            line.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            serde_json::to_writer(&mut file, &line).unwrap();
            file.write_all(b"\n").unwrap();
        }
    }
    file.flush().unwrap();
}

/// Pings from a client until `done`; the pongs it got meanwhile.
fn pongs_until(hub: &Hub, id: u64, rx: &Receiver<String>, done: impl Fn() -> bool) -> usize {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut pongs = 0;
    while !done() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the other work"
        );
        hub.receive(id, r#"{"type": "ping"}"#);
        pongs += drain(rx).iter().filter(|f| f["type"] == "pong").count();
    }
    pongs
}

/// Far more pongs than fit around the setup work (about 200 in a debug build), and far
/// fewer than fit while a 20 MB log is read.
const MANY_PONGS: usize = 2_000;

/// Pings from a client until `done`; when each pong came. The other work's whole run is
/// then checked for the longest silence, not for a count, which depends on the machine.
fn pong_times(hub: &Hub, id: u64, rx: &Receiver<String>, done: impl Fn() -> bool) -> Vec<Instant> {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut times = Vec::new();
    while !done() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the other work"
        );
        hub.receive(id, r#"{"type": "ping"}"#);
        let now = Instant::now();
        times.extend(
            drain(rx)
                .iter()
                .filter(|f| f["type"] == "pong")
                .map(|_| now),
        );
    }
    times
}

/// The longest gap between one pong and the next, `start` and `end` included.
fn longest_silence(start: Instant, times: &[Instant], end: Instant) -> Duration {
    let mut last = start;
    let mut longest = Duration::ZERO;
    for t in times.iter().chain(std::iter::once(&end)) {
        longest = longest.max(t.saturating_duration_since(last));
        last = *t;
    }
    longest
}

#[test]
fn catching_up_on_a_big_log_never_holds_the_other_clients() {
    // review PRO-6: a new subscription's first catch-up ran under the hub's lock
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let big = s._tmp.join("big.jsonl");
    big_log(&big, 2_000, 10_000);
    let hub = s.hub(false);
    let (a, rxa) = hub.connect();
    subscribe(&hub, a, "main");
    drain(&rxa);
    let (b, rxb) = hub.connect();
    let catching_up = {
        let hub = hub.clone();
        let sub = json!({"type": "subscribe", "sub": "main", "session": big, "history": "tail"});
        std::thread::spawn(move || hub.receive(b, &sub.to_string()))
    };
    let pongs = pongs_until(&hub, a, &rxa, || catching_up.is_finished());
    assert!(
        types(&drain(&rxb)).contains(&"session".to_string()),
        "b is greeted"
    );
    assert!(
        pongs >= MANY_PONGS,
        "a got {pongs} answers while b's session was read"
    );
}

#[test]
fn re_reading_a_big_archive_never_holds_the_other_clients() {
    // review STO-6: the recorder's takeover re-read and re-indexed the whole archive
    // under the hub's lock
    let s = setup();
    s.log("mixed.jsonl", "s1");
    // a small log whose archive is big: only the re-read is slow
    let log = s._tmp.join("rec.jsonl");
    std::fs::copy(fixtures().join("tasks.jsonl"), &log).unwrap();
    let archive = s.dirs.app.join("archive");
    std::fs::create_dir_all(&archive).unwrap();
    big_log(&archive.join("rec.jsonl"), 2_000, 10_000);
    let hub = s.hub(true);
    let (a, rxa) = hub.connect();
    subscribe(&hub, a, "main");
    hub.tick();
    drain(&rxa);
    let (b, rxb) = hub.connect();
    let following = {
        let hub = hub.clone();
        let sub = json!({"type": "subscribe", "sub": "main", "session": log, "history": "tail"});
        std::thread::spawn(move || {
            hub.receive(b, &sub.to_string());
            // until the recorder holds the archive's lock (it re-read the archive then)
            let mut frames = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(120);
            while !frames
                .iter()
                .any(|f: &Value| f["type"] == "recorder" && f["on"] == true)
            {
                assert!(Instant::now() < deadline, "the recorder never started");
                hub.tick();
                frames.extend(drain(&rxb));
            }
        })
    };
    let pongs = pongs_until(&hub, a, &rxa, || following.is_finished());
    following.join().unwrap();
    assert!(
        pongs >= MANY_PONGS,
        "a got {pongs} answers while the archive was re-read"
    );
}

#[test]
fn a_heavy_pane_query_never_holds_the_other_clients() {
    // review PRO-6 = STO-6: a user pane's SQL (up to 5 s) ran under the hub's lock
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let folder = s.project.join("pane");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>x</p>").unwrap();
    std::fs::write(
        folder.join("manifest.json"),
        json!({"id": "heavy", "title": "heavy", "permissions": {"query": true}}).to_string(),
    )
    .unwrap();
    let accepted = ccboard_core::panes::Accepted {
        query: true,
        network: vec![],
    };
    ccboard_core::panes::install(&s.dirs.app, &folder, &accepted).unwrap();
    let (a, rxa) = hub.connect();
    subscribe(&hub, a, "main");
    drain(&rxa);
    let (b, rxb) = hub.connect();
    // a pane query answers through the hub with its rows
    hub.receive(
        b,
        &json!({"type": "query", "pane": "heavy", "req": 1, "sql": "SELECT 1 + 1"}).to_string(),
    );
    let small = drain(&rxb);
    let small = small.iter().find(|f| f["type"] == "query").unwrap();
    assert_eq!(small["result"]["rows"], json!([[2]]), "{small}");
    // a count with no end: it always runs into the pane query's 5 s limit, on any
    // machine, so the other client is tested over the same 5 s everywhere
    let started = Instant::now();
    let querying = {
        let hub = hub.clone();
        let sql = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c";
        let frame = json!({"type": "query", "pane": "heavy", "req": 2, "sql": sql});
        std::thread::spawn(move || hub.receive(b, &frame.to_string()))
    };
    let pongs = pong_times(&hub, a, &rxa, || querying.is_finished());
    let ended = Instant::now();
    let answer = drain(&rxb);
    let answer = answer.iter().find(|f| f["type"] == "query").unwrap();
    assert_eq!(
        answer["error"], "the query was stopped after 5 seconds",
        "{answer}"
    );
    // answered throughout: under the hub's lock the query would have been a 5 s silence
    let silence = longest_silence(started, &pongs, ended);
    assert!(
        silence < Duration::from_secs(1),
        "a waited {silence:?} for an answer while b's query ran ({} answers)",
        pongs.len()
    );
}

#[test]
fn deltas_of_one_poll_keep_the_order_new_entries_arrived_in() {
    // review PRO-2: [upsert k1, upsert k2, upsert k1] went out as [k2, k1], so the board
    // listed k2 above k1
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let call = |id: &str| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "ls"}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "k1", "content": "ok"}]}});
    append(
        &log,
        format!("{}\n{}\n{result}\n", call("k1"), call("k2")).as_bytes(),
    );
    hub.tick();
    // one frame for the slice's changes of the tick (review PRO-14), in order
    let keys: Vec<Value> = drain(&rx)
        .iter()
        .filter(|f| f["type"] == "state" && f["slice"] == "calls")
        .flat_map(|f| {
            f["deltas"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![f["delta"].clone()])
        })
        .map(|d| d["key"].clone())
        .collect();
    assert_eq!(keys, [json!("k1"), json!("k2")]);
}

#[test]
fn system_samples_go_out_once_a_second_however_often_the_hub_ticks() {
    // review PRO-5: every tick (a log line, a client frame) sent a sample
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.receive(id, r#"{"type": "system_on", "sub": "main"}"#);
    drain(&rx);
    let samples = |frames: Vec<Value>| frames.iter().filter(|f| f["type"] == "system").count();
    let t0 = Instant::now();
    for ms in [0, 100, 400, 999] {
        hub.tick_at(t0 + Duration::from_millis(ms));
    }
    assert_eq!(samples(drain(&rx)), 1, "one sample in the first second");
    hub.tick_at(t0 + Duration::from_millis(1000));
    hub.tick_at(t0 + Duration::from_millis(1500));
    assert_eq!(samples(drain(&rx)), 1, "the next a second later");
}

#[test]
fn one_big_poll_never_drops_a_client_that_keeps_up() {
    // review PRO-14: a frame per delta, so 1,200 new calls in one poll overflowed the
    // 1,000-frame queue of a client that drains after every tick
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.tick();
    drain(&rx);
    let mut lines = String::new();
    for i in 0..1_200 {
        let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": format!("many{i}"), "name": "Bash", "input": {"command": "ls"}}]}});
        lines += &format!("{call}\n");
    }
    append(&log, lines.as_bytes());
    hub.tick();
    let frames = drain(&rx);
    assert_eq!(hub.clients(), 1, "the client was dropped");
    let upserts: usize = frames
        .iter()
        .filter(|f| f["type"] == "state" && f["slice"] == "calls")
        .map(|f| f["deltas"].as_array().map_or(1, Vec::len))
        .sum();
    assert_eq!(upserts, 1_200);
}

#[test]
fn a_second_subscriber_gets_the_drift_counts_and_a_switch_to_a_clean_log_sends_zeros() {
    // review PRO-1: `skipped` went out only when its total changed
    let s = setup();
    s.log("mixed.jsonl", "first");
    let hub = s.hub(false);
    let (a, rxa) = hub.connect();
    subscribe(&hub, a, "main");
    hub.tick();
    let skipped = |frames: &[Value]| frames.iter().find(|f| f["type"] == "skipped").cloned();
    let first = skipped(&drain(&rxa)).expect("the first board's counts");
    assert_eq!(first["counts"]["bad-json"], 2);
    let (b, rxb) = hub.connect();
    subscribe(&hub, b, "main");
    let second = skipped(&drain(&rxb)).expect("the second board's counts");
    assert_eq!(second["counts"], first["counts"]);
    // a new session with no skipped lines: the boards hear its counts are none
    s.log("tasks.jsonl", "second");
    let frames = tick_until(
        &hub,
        &rxa,
        Instant::now() + Duration::from_secs(2),
        "session",
    );
    let clean = skipped(&frames).expect("the new session's counts");
    assert_eq!(clean["counts"], json!({}));
}

#[test]
fn turning_recording_off_tells_the_boards_and_the_archive_stops_growing() {
    // review PRO-1, PRO-18: the recorder's state went out only when its owner flag changed
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    let frames = tick_until(&hub, &rx, Instant::now(), "recorder");
    let on = frames.iter().find(|f| f["type"] == "recorder").unwrap();
    assert_eq!(on["on"], true);
    // a second board hears it too, when it subscribes
    let (b, rxb) = hub.connect();
    subscribe(&hub, b, "main");
    let greeted = drain(&rxb);
    let told = greeted.iter().find(|f| f["type"] == "recorder");
    assert_eq!(told.map(|f| f["on"].clone()), Some(json!(true)));
    hub.set_recording(false);
    hub.tick();
    let off = drain(&rx);
    let off = off
        .iter()
        .find(|f| f["type"] == "recorder")
        .expect("a recorder frame");
    assert_eq!(off["on"], false);
    let archived = s.dirs.app.join("archive/s1.jsonl");
    let size = std::fs::metadata(&archived).unwrap().len();
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "late", "name": "Bash", "input": {"command": "ls"}}]}});
    append(&log, format!("{call}\n").as_bytes());
    hub.tick();
    assert_eq!(std::fs::metadata(&archived).unwrap().len(), size);
}

#[test]
fn the_first_page_starts_on_a_turns_first_event() {
    // review PRO-4: the page began inside a turn, and nothing brought the turn's start back
    use ccboard_core::protocol::hub::FIRST_PAGE;
    let s = setup();
    let mut data = String::new();
    for g in 0..(FIRST_PAGE / 3 + 200) {
        let id = format!("t{g}");
        let lines = [
            json!({"type": "user", "message": {"role": "user", "content": format!("p{g}")}}),
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "ls"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}}),
        ];
        for l in lines {
            data += &format!("{l}\n");
        }
    }
    std::fs::write(s.logs().join("turns.jsonl"), data).unwrap();
    let hub = s.hub(false);
    let page = |history: Value| {
        let (id, rx) = hub.connect();
        let sub = json!({"type": "subscribe", "sub": "main", "project": null, "history": history});
        hub.receive(id, &sub.to_string());
        let chunks: Vec<Value> = drain(&rx)
            .into_iter()
            .filter(|f| f["type"] == "snapshot")
            .collect();
        let events: Vec<Value> = chunks
            .iter()
            .flat_map(|f| f["events"].as_array().unwrap().clone())
            .collect();
        (events, chunks.last().unwrap()["before"].as_u64().unwrap())
    };
    let (all, none_before) = page(json!(1_000_000));
    assert_eq!(none_before, 0);
    assert_ne!(
        (all.len() - FIRST_PAGE) % 3,
        0,
        "the plain cut falls inside a turn"
    );
    let (events, before) = page(json!("all"));
    assert_eq!(events[0]["kind"], "UserPrompt", "{}", events[0]);
    let turn = events[0]["turn"].clone();
    assert!(all.iter().filter(|e| e["turn"] == turn).count() <= events.len());
    assert_eq!(before as usize + events.len(), all.len());
}

#[test]
fn export_refuses_a_session_id_that_leaves_the_archive() {
    // review PRO-7 = STO-9: `export` joined the id to the archive folder unchecked
    let s = setup();
    let outside = s.logs().join("secret.jsonl");
    std::fs::copy(fixtures().join("mixed.jsonl"), &outside).unwrap();
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    drain(&rx);
    let archive = s.dirs.app.join("archive");
    std::fs::create_dir_all(&archive).unwrap();
    // from the archive folder up to the temp folder, then down to the log
    let up = "../".repeat(
        archive
            .strip_prefix(&s._tmp.0)
            .unwrap()
            .components()
            .count(),
    );
    let rel = outside.strip_prefix(&s._tmp.0).unwrap().with_extension("");
    let session = format!("{up}{}", rel.display());
    assert!(
        archive.join(format!("{session}.jsonl")).is_file(),
        "the path reaches the log"
    );
    for session in [session.as_str(), "", "a/b", "a\\b"] {
        let frame = json!({"type": "export", "session": session, "format": "md", "redact": false, "full": true});
        hub.receive(id, &frame.to_string());
        let reply = drain(&rx);
        assert_eq!(reply.len(), 1);
        assert_eq!(
            (reply[0]["type"].clone(), reply[0]["code"].clone()),
            (json!("error"), json!("no_session")),
            "{session:?}"
        );
    }
}

#[test]
fn a_day_older_than_the_newest_500_sessions_still_lists_its_sessions() {
    // review PRO-8 = STO-2: the day filter ran after the newest-500 cut
    let s = setup();
    let hub = s.hub(true);
    let (id, rx) = hub.connect();
    drain(&rx);
    {
        use ccboard_core::store::{db, db_path};
        let conn = db::open(&db_path(&s.dirs.app)).unwrap();
        let add = |id: &str, started: &str| {
            conn.execute(
                "INSERT INTO sessions(id, started, last_update) VALUES (?1, ?2, ?2)",
                [id, started],
            )
            .unwrap();
        };
        for i in 0..500 {
            add(
                &format!("new{i}"),
                &format!("2026-11-20T12:{:02}:00.000Z", i % 60),
            );
        }
        // noon UTC: 1 November in every time zone from UTC-11 to UTC+11
        add("old", "2026-11-01T12:00:00.000Z");
    }
    hub.receive(id, r#"{"type": "sessions", "day": "2026-11-01"}"#);
    let reply = drain(&rx);
    let ids: Vec<Value> = reply[0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    assert_eq!(ids, [json!("old")]);
}

#[test]
fn a_history_answer_names_its_turn_even_when_empty() {
    // review PRO-9 = BRD-7: an empty answer carried nothing to tell which request it was
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    drain(&rx);
    for turn in [2, 999] {
        hub.receive(
            id,
            &json!({"type": "history", "sub": "main", "turn": turn}).to_string(),
        );
        let frames = drain(&rx);
        assert!(!frames.is_empty());
        for f in &frames {
            assert_eq!(f["turn"], turn, "{f}");
        }
    }
}

#[test]
fn two_targets_on_one_session_share_selections_and_notify_once() {
    // review PRO-10: the app follows `any`, a tab `project: null`, the strip a session id:
    // one session, three entries; select went to one entry's clients, and each entry's
    // notifier posted the same event
    let s = setup();
    let log = s.log("mixed.jsonl", "s1");
    let notes = Arc::new(Notes::default());
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: notes.clone(),
    });
    std::fs::write(
        s.dirs.claude.join("sessions/1.json"),
        json!({"pid": std::process::id(), "sessionId": "s1", "status": "busy"}).to_string(),
    )
    .unwrap();
    let (a, rxa) = hub.connect();
    subscribe(&hub, a, "main");
    let (b, rxb) = hub.connect();
    let by_path = json!({"type": "subscribe", "sub": "pinned", "session": log, "history": "tail"});
    hub.receive(b, &by_path.to_string());
    hub.tick();
    hub.tick();
    drain(&rxa);
    drain(&rxb);
    hub.receive(
        a,
        &json!({"type": "select", "sub": "main", "turn": 2, "seq": 31, "src": "messages"})
            .to_string(),
    );
    let got = drain(&rxb);
    let select = got
        .iter()
        .find(|f| f["type"] == "select")
        .expect("b sees a's selection");
    assert_eq!(
        (select["sub"].clone(), select["turn"].clone()),
        (json!("pinned"), json!(2))
    );
    assert!(
        drain(&rxa).iter().all(|f| f["type"] != "select"),
        "not back to a"
    );
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "twice", "name": "Bash", "input": {"command": "rm -rf ~/secret-project"}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "twice", "content": ""}]}});
    append(&log, format!("{call}\n{result}\n").as_bytes());
    hub.tick();
    hub.tick();
    let posted = notes.0.lock().unwrap().clone();
    assert_eq!(posted.len(), 1, "{posted:?}");
}

#[test]
fn a_subscription_from_a_client_already_gone_leaves_nothing_open() {
    // review PRO-11: the entry was made before the client was looked up, with nobody to
    // release it, so it was followed (and recorded) for good
    use ccboard_core::protocol::hub::IDLE_CLOSE;
    let s = setup();
    s.log("mixed.jsonl", "s1");
    std::fs::create_dir_all(s.dirs.app.join("archive")).unwrap();
    std::fs::copy(
        fixtures().join("mixed.jsonl"),
        s.dirs.app.join("archive/old.jsonl"),
    )
    .unwrap();
    let hub = s.hub(false);
    let (id, _rx) = hub.connect();
    hub.disconnect(id);
    subscribe(&hub, id, "main");
    hub.receive(
        id,
        &json!({"type": "replay", "sub": "r", "session": "old", "speed": 0}).to_string(),
    );
    hub.tick_at(Instant::now() + IDLE_CLOSE + Duration::from_secs(1));
    assert_eq!(hub.followers(), 0);
}

#[test]
fn without_a_database_unknown_and_repeated_hello_frames_are_still_ignored() {
    // review PRO-16: they fell through to the store's requests, answered `no_store`
    let s = setup();
    let not_a_folder = s._tmp.join("app-file");
    std::fs::write(&not_a_folder, "").unwrap();
    let hub = Hub::new(HubConfig {
        dirs: Dirs {
            claude: s.dirs.claude.clone(),
            app: not_a_folder,
        },
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (id, rx) = hub.connect();
    drain(&rx);
    hub.receive(id, r#"{"type": "settings_get"}"#);
    assert_eq!(drain(&rx)[0]["code"], "no_store", "there is no database");
    hub.receive(
        id,
        r#"{"type": "hello", "v": 1, "token": "t", "client": "x"}"#,
    );
    hub.receive(id, r#"{"type": "from_the_future", "x": 1}"#);
    assert_eq!(drain(&rx), Vec::<Value>::new());
}

#[test]
fn recording_forced_off_stays_off_whatever_the_settings_say() {
    // review PRO-17 = SYS-18: `ccboard serve --no-record` set only the starting value; a
    // board's Recording toggle turned it on
    let s = setup();
    s.log("mixed.jsonl", "s1");
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: true,
        shell: Arc::new(NoopShell),
    });
    let (id, rx) = hub.connect();
    subscribe(&hub, id, "main");
    hub.receive(
        id,
        &json!({"type": "settings_put", "values": {"recording": true}}).to_string(),
    );
    hub.set_recording(true);
    hub.tick();
    hub.tick();
    assert!(!hub.recording());
    assert!(!s.dirs.app.join("archive/s1.jsonl").exists());
    drain(&rx);
}

/// A host whose webhook test answers 200 for one address and fails for the others.
struct Poster;

impl Shell for Poster {
    fn notify(&self, _title: &str, _body: &str, _session: &str, _turn: u32) {}
    fn open_url(&self, _url: &str) {}
    fn set_tray(&self, _info: &ccboard_core::shell::TrayInfo) {}
    fn save_file(&self, _name: &str, _content: &[u8]) -> std::io::Result<Option<PathBuf>> {
        Ok(None)
    }
    fn webhook_test(&self, url: &str) -> Result<u16, String> {
        match url {
            "https://ntfy.sh/ok" => Ok(200),
            "https://ntfy.sh/no" => Ok(403),
            _ => Err("could not connect to https://example.org".into()),
        }
    }
}

#[test]
fn a_webhook_test_answers_the_client_that_asked() {
    // owner's note 31: Settings → Send a test, so a webhook that never arrives says why
    let s = setup();
    let hub = Hub::new(HubConfig {
        dirs: s.dirs.clone(),
        project: s.project.clone(),
        record: false,
        forced_off: false,
        shell: Arc::new(Poster),
    });
    let (id, rx) = hub.connect();
    let (other, other_rx) = hub.connect();
    drain(&rx);
    drain(&other_rx);
    let answer = |url: &str| {
        hub.receive(id, &json!({"type": "webhook_test", "url": url}).to_string());
        let mut got = Vec::new();
        wait_until(
            || {
                got.extend(drain(&rx));
                !got.is_empty()
            },
            Duration::from_secs(10),
            "the answer",
        );
        got.remove(0)
    };
    assert_eq!(
        answer(" https://ntfy.sh/ok "),
        json!({"type": "webhook_test", "ok": true, "message": "sent (200)"})
    );
    assert_eq!(
        answer("https://ntfy.sh/no"),
        json!({"type": "webhook_test", "ok": false, "message": "sent (403)"})
    );
    let failed = answer("https://example.org/x");
    assert_eq!(failed["ok"], false);
    assert_eq!(
        failed["message"],
        "could not connect to https://example.org"
    );
    assert!(drain(&other_rx).is_empty(), "only the client that asked");
    let _ = other;
}

#[test]
fn a_host_without_network_says_so() {
    let s = setup();
    let hub = s.hub(false);
    let (id, rx) = hub.connect();
    drain(&rx);
    hub.receive(
        id,
        r#"{"type": "webhook_test", "url": "https://ntfy.sh/x"}"#,
    );
    let mut got = Vec::new();
    wait_until(
        || {
            got.extend(drain(&rx));
            !got.is_empty()
        },
        Duration::from_secs(10),
        "the answer",
    );
    assert_eq!(got[0]["ok"], false);
    assert!(got[0]["message"].as_str().unwrap().contains("no webhook"));
}
