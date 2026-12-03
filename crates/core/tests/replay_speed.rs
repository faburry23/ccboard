//! Replay speed (PLAN 1.5): a 220 MB, 30k-line log must replay in under 2 s on the
//! owner's Mac. Slow in a debug build, so it is opt-in:
//!
//! `cargo test --release -p ccboard-core --test replay_speed -- --ignored --nocapture`

mod common;

use std::io::Write;
use std::time::{Duration, Instant};

use ccboard_core::follow::{Follower, Options, Session, Source};
use ccboard_core::paths::Dirs;
use common::{TempDir, fixtures};
use serde_json::{Value, json};

/// Groups of three lines (prompt, Bash call, large result) shaped like the fixtures.
fn write_log(path: &std::path::Path, groups: usize, output_bytes: usize) -> (u64, usize) {
    let fixture = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let envelope: Value = serde_json::from_str(fixture.lines().next().unwrap()).unwrap();
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let output: String = "x".repeat(output_bytes - 1) + "\n";
    let mut lines = 0;
    for g in 0..groups {
        let id = format!("toolu_{g}");
        let ts = format!("2026-11-24T10:{:02}:{:02}.000Z", (g / 60) % 60, g % 60);
        let with = |extra: Value| {
            let mut line = envelope.clone();
            line.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            line["timestamp"] = json!(ts);
            line
        };
        let prompt = with(
            json!({"type": "user", "message": {"role": "user", "content": format!("prompt {g}")}}),
        );
        let call = with(
            json!({"type": "assistant", "message": {"role": "assistant", "stop_reason": "tool_use",
            "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "make test"}}]}}),
        );
        let result = with(json!({"type": "user",
            "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": output, "is_error": false}]},
            "toolUseResult": {"stdout": output, "stderr": "", "interrupted": false}}));
        for line in [prompt, call, result] {
            serde_json::to_writer(&mut file, &line).unwrap();
            file.write_all(b"\n").unwrap();
            lines += 1;
        }
    }
    file.flush().unwrap();
    (std::fs::metadata(path).unwrap().len(), lines)
}

#[test]
#[ignore]
fn replay_of_a_220_mb_log() {
    let tmp = TempDir::new();
    let path = tmp.join("big.jsonl");
    let (bytes, lines) = write_log(&path, 10_000, 11_000);
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    let session = Session {
        path,
        session_id: "big".into(),
        source: Source::Explicit,
        started: 0.0,
        active: 0.0,
    };
    let start = Instant::now();
    let mut follower = Follower::new(session, &dirs, Options::default());
    let mut events = 0;
    let mut first = None;
    loop {
        let batch = follower.poll();
        if first.is_none() && !batch.events.is_empty() {
            first = Some(start.elapsed());
        }
        events += batch.events.len();
        if !follower.replaying() {
            break;
        }
    }
    let total = start.elapsed();
    println!(
        "{:.0} MB, {lines} lines, {events} events: first batch {:.2} s, complete {:.2} s",
        bytes as f64 / 1e6,
        first.unwrap().as_secs_f64(),
        total.as_secs_f64()
    );
    assert!(bytes > 220_000_000 && lines == 30_000);
    assert!(total.as_secs_f64() < 2.0, "replay took {total:?}");
}

#[test]
#[ignore]
fn a_paced_replay_of_a_220_mb_archive_starts_in_under_2_s() {
    // review.md B.6: what the hub does for `replay {speed: 0}` before greeting anyone
    use ccboard_core::follow::tailer::Tailer;
    let tmp = TempDir::new();
    let path = tmp.join("big.jsonl");
    let (bytes, _) = write_log(&path, 10_000, 11_000);
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    let session = Session {
        path,
        session_id: "big".into(),
        source: Source::Explicit,
        started: 0.0,
        active: 0.0,
    };
    let start = Instant::now();
    let mut follower = Follower::with_tailer(session, &dirs, Options::default(), |p, _| {
        Tailer::paced(p, 0.0)
    });
    let mut events = 0;
    while follower.replaying() {
        events += follower.poll().events.len();
    }
    let total = start.elapsed();
    println!(
        "{:.0} MB paced: {events} events in {:.2} s",
        bytes as f64 / 1e6,
        total.as_secs_f64()
    );
    assert!(events > 0);
    assert!(total.as_secs_f64() < 2.0, "paced replay took {total:?}");
}

#[test]
#[ignore]
fn history_of_turn_1_of_a_220_mb_log_in_under_200_ms() {
    // review.md B.7: `[` on turn 1 reads that turn only, from where it starts
    let tmp = TempDir::new();
    let path = tmp.join("big.jsonl");
    write_log(&path, 10_000, 11_000);
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    let session = Session {
        path,
        session_id: "big".into(),
        source: Source::Explicit,
        started: 0.0,
        active: 0.0,
    };
    let mut follower = Follower::new(session, &dirs, Options::default());
    while follower.replaying() {
        follower.poll();
    }
    let start = Instant::now();
    let turn = follower.reread_turn(1);
    let took = start.elapsed();
    println!(
        "turn 1: {} events, {} bytes read in {took:?}",
        turn.events.len(),
        turn.read
    );
    assert_eq!(turn.events.len(), 3);
    assert!(took.as_millis() < 200, "{took:?}");
}

/// This process's resident memory, in bytes.
fn rss() -> u64 {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let pid = Pid::from_u32(std::process::id());
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map_or(0, |p| p.memory())
}

#[test]
#[ignore]
fn a_first_subscription_to_a_220_mb_log_stays_small() {
    // 9.7c: a hub greeting one subscriber on the generated log sends the newest
    // FIRST_PAGE events, not 20,000 of 11 KB: the process grows by under 150 MB (it peaked
    // at 701 MB before, docs/MEASURE.md, review B.14)
    use std::sync::Arc;

    use ccboard_core::protocol::hub::{FIRST_PAGE, Hub, HubConfig};
    use ccboard_core::shell::NoopShell;
    let tmp = TempDir::new();
    let path = tmp.join("big.jsonl");
    let (bytes, _) = write_log(&path, 10_000, 11_000);
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    let session = std::fs::canonicalize(&path).unwrap();
    let before = rss();
    // the peak is during the replay and the greeting, not after: sampled all along
    // (review FOL-11; the sleep is the sampling interval, not a wait)
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    let (stop, sampled) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicU64::new(0)),
    );
    let sampler = {
        let (stop, sampled) = (stop.clone(), sampled.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                sampled.fetch_max(rss(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    };
    let start = Instant::now();
    let hub = Hub::new(HubConfig {
        dirs,
        project: tmp.join("project"),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (id, rx) = hub.connect();
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "main", "session": session, "history": "all"})
            .to_string(),
    );
    hub.tick();
    let greeted = start.elapsed();
    // the frames wait in the queue now: the most this greeting holds at once
    let queued = rss();
    let (mut snapshot_events, mut frame_bytes, mut before_field) = (0, 0, None);
    while let Ok(text) = rx.try_recv() {
        frame_bytes += text.len();
        let frame: Value = serde_json::from_str(&text).unwrap();
        if frame["type"] == "snapshot" {
            snapshot_events += frame["events"].as_array().unwrap().len();
            if frame.get("before").is_some() {
                before_field = frame["before"].as_u64();
            }
        }
    }
    let after = rss();
    stop.store(true, Ordering::Relaxed);
    sampler.join().unwrap();
    let peak = sampled.load(Ordering::Relaxed).max(queued).max(after);
    let growth = peak.saturating_sub(before);
    println!(
        "{:.0} MB log: greeted in {:.2} s; {snapshot_events} events, {:.1} MB of frames; \
         RSS {:.0} MB before, {:.0} MB peak, {:.0} MB queued, {:.0} MB drained: +{:.0} MB",
        bytes as f64 / 1e6,
        greeted.as_secs_f64(),
        frame_bytes as f64 / 1e6,
        before as f64 / 1e6,
        peak as f64 / 1e6,
        queued as f64 / 1e6,
        after as f64 / 1e6,
        growth as f64 / 1e6,
    );
    assert_eq!(snapshot_events, FIRST_PAGE);
    assert!(before_field.unwrap_or(0) > 0, "older events left out");
    assert!(growth < 150_000_000, "grew {growth} bytes");
}
