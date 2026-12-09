//! The follower and the live status, ported from the reference's tests, plus the
//! status inference rules and a growing log seen through file-system notifications.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use ccboard_core::adapter::Adapter;
use ccboard_core::follow::status::{LogFacts, StatusReader, infer, live_sessions};
use ccboard_core::follow::tailer::Tailer;
use ccboard_core::follow::watch::Watch;
use ccboard_core::follow::{Follower, LiveState, Options, Session, Source};
use ccboard_core::model::Event;
use ccboard_core::paths::Dirs;
use common::{TempDir, append, fixtures, parse_bytes, set_mtime, wait_until};
use serde_json::json;

struct Setup {
    tmp: TempDir,
    dirs: Dirs,
}

fn setup() -> Setup {
    let tmp = TempDir::new();
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    std::fs::create_dir_all(dirs.claude.join("sessions")).unwrap();
    std::fs::create_dir_all(&dirs.app).unwrap();
    Setup { tmp, dirs }
}

impl Setup {
    fn session(&self, fixture: &str) -> Session {
        let path = self.tmp.join(fixture);
        std::fs::copy(fixtures().join(fixture), &path).unwrap();
        session_at(path)
    }

    fn live_file(&self, body: serde_json::Value) {
        std::fs::write(self.dirs.claude.join("sessions/1.json"), body.to_string()).unwrap();
    }

    /// What the hook writes on SessionEnd for `id`, at `t`.
    fn ended(&self, id: &str, t: f64) {
        let dir = self.dirs.app.join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        let mark = dir.join(format!("{id}.ended"));
        std::fs::write(&mark, format!("{t}\n")).unwrap();
        set_mtime(&mark, t);
    }

    /// What the hook writes on SessionEnd since note 29: the time and the processes above
    /// the hook (the Claude Code process that ended is one of them).
    fn ended_by(&self, id: &str, t: f64, pids: &[u32]) {
        let dir = self.dirs.app.join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        let mark = dir.join(format!("{id}.ended"));
        std::fs::write(&mark, json!({"time": t, "pids": pids}).to_string()).unwrap();
        set_mtime(&mark, t);
    }
}

fn session_at(path: PathBuf) -> Session {
    Session {
        path,
        session_id: "s1".into(),
        source: Source::Explicit,
        started: 0.0,
        active: 0.0,
    }
}

fn drain(f: &mut Follower) -> Vec<Event> {
    let mut events = Vec::new();
    loop {
        let batch = f.poll();
        events.extend(batch.events);
        if !f.replaying() && batch.read == 0 {
            return events;
        }
    }
}

fn direct(path: &Path) -> Vec<Event> {
    parse_bytes(&std::fs::read(path).unwrap()).1
}

// ---- replay ---------------------------------------------------------------------------

#[test]
fn replay_equals_feeding_the_adapter_directly() {
    let s = setup();
    let session = s.session("mixed.jsonl");
    let mut f = Follower::new(session.clone(), &s.dirs, Options::default());
    let first = f.poll();
    assert!(first.replay, "replaying until caught up");
    let mut events = first.events;
    events.extend(drain(&mut f));
    let want = direct(&session.path);
    assert_eq!(events, want);
    assert_eq!(f.history().cloned().collect::<Vec<_>>(), want);
    assert!(!f.replaying());
    assert!(f.adapter().meta().turns > 0);
}

#[test]
fn replay_in_small_reads_gives_the_same_events() {
    let s = setup();
    let session = s.session("mixed.jsonl");
    let small = |path: &Path, offset| Tailer::with_chunk(path, offset, 512);
    let mut f = Follower::with_tailer(session.clone(), &s.dirs, Options::default(), small);
    assert_eq!(drain(&mut f), direct(&session.path));
}

#[test]
fn a_growing_log() {
    let s = setup();
    let path = s.tmp.join("grow.jsonl");
    append(
        &path,
        b"{\"type\":\"user\",\"message\":{\"content\":\"one\"}}\n{\"type\":\"user\",\"mess",
    );
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    assert_eq!(drain(&mut f).len(), 1, "the partial line waits");
    append(&path, b"age\":{\"content\":\"two\"}}\n");
    let events = drain(&mut f);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].turn, 2);
}

#[test]
fn file_system_notifications_report_a_growing_log() {
    let s = setup();
    let path = s.tmp.join("watched.jsonl");
    append(&path, b"");
    let watch = Watch::new(&[s.tmp.0.as_path()]);
    assert!(watch.watching);
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    drain(&mut f);
    append(
        &path,
        b"{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\n",
    );
    let mut events = Vec::new();
    wait_until(
        || {
            if watch.wait(Duration::from_millis(100)) {
                events.extend(f.poll().events);
            }
            !events.is_empty()
        },
        Duration::from_secs(5),
        "a notification for the appended line",
    );
    assert_eq!(events.len(), 1);
}

#[test]
fn tail_skips_the_history_but_keeps_turn_numbers() {
    let s = setup();
    let session = s.session("mixed.jsonl");
    let mut f = Follower::new(session.clone(), &s.dirs, Options { tail: true });
    assert!(drain(&mut f).is_empty(), "nothing new to show");
    let turns = f.adapter().meta().turns;
    append(
        &session.path,
        b"{\"type\":\"user\",\"timestamp\":\"2026-11-24T12:00:00.000Z\",\"message\":{\"role\":\"user\",\"content\":\"next\"}}\n",
    );
    let new = drain(&mut f);
    assert_eq!(f.adapter().meta().turns, turns + 1);
    assert_eq!(new.last().unwrap().turn, turns + 1);
}

#[test]
fn truncation_sets_reset_and_starts_over() {
    let s = setup();
    let session = s.session("mixed.jsonl");
    let mut f = Follower::new(session.clone(), &s.dirs, Options::default());
    drain(&mut f);
    let data = std::fs::read(&session.path).unwrap();
    let first = &data[..data.iter().position(|b| *b == b'\n').unwrap() + 1];
    std::fs::write(&session.path, first).unwrap();
    let batch = f.poll();
    assert!(batch.reset && batch.replay);
    assert_eq!(batch.events, direct(&session.path));
    assert_eq!(f.history().cloned().collect::<Vec<_>>(), batch.events);
}

#[test]
fn a_replaced_file_starts_over() {
    let s = setup();
    let session = s.session("mixed.jsonl");
    let mut f = Follower::new(session.clone(), &s.dirs, Options::default());
    drain(&mut f);
    let other = s.tmp.join("other.jsonl");
    std::fs::copy(fixtures().join("tasks.jsonl"), &other).unwrap();
    std::fs::rename(&other, &session.path).unwrap();
    let batch = f.poll();
    assert!(batch.reset);
    let mut events = batch.events;
    events.extend(drain(&mut f));
    assert_eq!(events, direct(&session.path));
}

#[test]
fn events_of_turn() {
    let s = setup();
    let mut f = Follower::new(s.session("mixed.jsonl"), &s.dirs, Options::default());
    drain(&mut f);
    let two = f.events_of_turn(2, None).unwrap();
    assert_eq!(two[0].turn, 2);
    // only that turn: not a copy of every later event (review PRO-12)
    assert!(
        f.history().any(|e| e.turn > 2),
        "the fixture has a later turn"
    );
    assert!(
        two.iter().all(|e| e.turn == 2),
        "{:?}",
        two.iter().map(|e| e.turn).collect::<Vec<_>>()
    );
    assert_eq!(f.events_of_turn(2, Some(1)).unwrap().len(), 1);
    assert!(f.events_of_turn(999, None).is_none());
}

// ---- live status ----------------------------------------------------------------------

#[test]
fn live_status_states() {
    let s = setup();
    let me = std::process::id();
    let now: i64 = 1_764_000_000_000;
    let mut reader = StatusReader::new(&s.dirs, "s");
    let read = |reader: &mut StatusReader| reader.read(LogFacts::default());
    s.live_file(json!({"pid": me, "sessionId": "s", "status": "busy", "statusUpdatedAt": now}));
    assert_eq!(read(&mut reader).state, LiveState::Working);
    s.live_file(json!({"pid": me, "sessionId": "s", "status": "idle", "statusUpdatedAt": now}));
    assert_eq!(read(&mut reader).state, LiveState::YourTurn);
    s.live_file(
        json!({"pid": me, "sessionId": "s", "status": "waiting", "waitingFor": "permission prompt",
                       "statusUpdatedAt": now}),
    );
    let st = read(&mut reader);
    assert_eq!(st.state, LiveState::NeedsApproval);
    assert_eq!(
        (st.detail.as_deref(), st.since, st.inferred),
        (Some("permission prompt"), Some(now), false)
    );
    s.live_file(
        json!({"pid": me, "sessionId": "s", "status": "waiting", "waitingFor": "dialog open"}),
    );
    assert_eq!(read(&mut reader).state, LiveState::NeedsInput);
}

#[test]
fn other_sessions_and_dead_processes() {
    let s = setup();
    std::fs::write(
        s.dirs.claude.join("sessions/1.json"),
        json!({"pid": std::process::id(), "sessionId": "other", "status": "busy"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        s.dirs.claude.join("sessions/2.json"),
        json!({"pid": 999_999_999u32, "sessionId": "s", "status": "busy"}).to_string(),
    )
    .unwrap();
    let busy_log = LogFacts {
        open_call: true,
        ..LogFacts::default()
    };
    let st = StatusReader::new(&s.dirs, "s").read(busy_log);
    assert_eq!(
        (st.state, st.inferred),
        (LiveState::NotRunning, false),
        "its process is gone"
    );
}

#[test]
fn an_ended_session_is_not_running_never_inferred() {
    // follow plan FLW-2: an `/exit`ed session whose last event is an answer showed "your
    // turn" for ever (note 14)
    let s = setup();
    let answered = LogFacts {
        answered: true,
        ..LogFacts::default()
    };
    let read = || StatusReader::new(&s.dirs, "s").read(answered);
    assert_eq!(
        read().state,
        LiveState::YourTurn,
        "inferred before the mark"
    );
    s.ended("s", 1_000.0);
    let st = read();
    assert_eq!((st.state, st.inferred), (LiveState::NotRunning, false));
    // its process still alive (or its pid reused), started before the mark: ended
    let me = std::process::id();
    s.live_file(json!({"pid": me, "sessionId": "s", "status": "idle", "startedAt": 900_000}));
    let st = read();
    assert_eq!((st.state, st.inferred), (LiveState::NotRunning, false));
    // a process started after the mark (a resume) runs
    s.live_file(json!({"pid": me, "sessionId": "s", "status": "busy", "startedAt": 1_100_000}));
    assert_eq!(read().state, LiveState::Working);
}

#[test]
fn live_sessions_say_whether_a_session_has_a_log_yet() {
    // owner's note 34: `claude --resume` first runs under a temporary session id (the
    // picker) that never writes a log; a fresh `claude` has none until its first prompt
    let s = setup();
    let me = std::process::id();
    s.live_file(json!({"pid": me, "sessionId": "s", "cwd": "/p", "status": "idle"}));
    let has = |s: &Setup| live_sessions(&s.dirs)[0].has_log;
    assert!(!has(&s), "no log yet");
    let folder =
        s.dirs
            .claude
            .join("projects")
            .join(ccboard_core::follow::locator::encode_project(
                std::path::Path::new("/p"),
            ));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("s.jsonl"), b"{}\n").unwrap();
    assert!(has(&s), "its log is written");
}

#[test]
fn live_sessions_leave_out_an_ended_one_and_carry_the_pid() {
    // follow plan FLW-2: the strip and the tray show an `/exit`ed session as ended while
    // its process is still there; a pid reused after it cannot bring it back
    let s = setup();
    let me = std::process::id();
    s.live_file(
        json!({"pid": me, "sessionId": "s", "cwd": "/p", "status": "idle",
                       "startedAt": 900_000}),
    );
    let live = live_sessions(&s.dirs);
    assert_eq!(
        live.iter()
            .map(|l| (l.id.as_str(), l.pid))
            .collect::<Vec<_>>(),
        [("s", Some(me))]
    );
    s.ended("s", 1_000.0);
    assert!(live_sessions(&s.dirs).is_empty(), "ended after it started");
    s.live_file(
        json!({"pid": me, "sessionId": "s", "cwd": "/p", "status": "idle",
                       "startedAt": 1_100_000}),
    );
    assert_eq!(live_sessions(&s.dirs).len(), 1, "started after the mark");
}

#[test]
fn an_ended_mark_hides_only_the_process_that_ended() {
    // owner's note 29: a session resumed in a second process, that copy closed: the mark
    // is the session's, and it hid the first process, still running
    let s = setup();
    let me = std::process::id();
    s.live_file(
        json!({"pid": me, "sessionId": "s", "cwd": "/p", "status": "idle",
                       "startedAt": 900_000}),
    );
    // another process ended it: this one still runs
    s.ended_by("s", 1_000.0, &[999_999_998, 1]);
    assert_eq!(live_sessions(&s.dirs).len(), 1, "another process ended");
    let st = StatusReader::new(&s.dirs, "s").read(LogFacts::default());
    assert_eq!(st.state, LiveState::YourTurn);
    // this process ended it
    s.ended_by("s", 1_000.0, &[me]);
    assert!(live_sessions(&s.dirs).is_empty(), "this process ended");
    let st = StatusReader::new(&s.dirs, "s").read(LogFacts::default());
    assert_eq!(st.state, LiveState::NotRunning);
}

#[test]
fn inference_when_claude_code_wrote_no_live_file() {
    let facts = |open_question, open_call, answered| LogFacts {
        open_question,
        open_call,
        answered,
    };
    assert_eq!(infer(facts(true, true, false)).state, LiveState::NeedsInput);
    assert_eq!(infer(facts(false, true, false)).state, LiveState::Working);
    assert_eq!(infer(facts(false, false, true)).state, LiveState::YourTurn);
    assert_eq!(
        infer(facts(false, false, false)).state,
        LiveState::NotRunning
    );
    assert!(infer(facts(false, false, false)).inferred);
}

#[test]
fn the_follower_infers_from_its_log() {
    let s = setup();
    let path = s.tmp.join("infer.jsonl");
    let call = json!({"type": "assistant", "message": {"stop_reason": "tool_use",
        "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "make"}}]}});
    append(&path, format!("{call}\n").as_bytes());
    // the clock stands still: only the wake makes the follower read the status again
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default())
        .with_clock(Box::new(|| Duration::ZERO));
    set_mtime(&path, 1_000.0);
    let batch = f.poll();
    let working = batch.status.unwrap();
    assert_eq!(working.state, LiveState::Working);
    assert_eq!(working.since, Some(1_000_000), "when the log last changed");
    assert_eq!(f.doing(), "$ make");
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]}});
    let answer = json!({"type": "assistant", "message": {"stop_reason": "end_turn", "content": [{"type": "text", "text": "Built."}]}});
    append(&path, format!("{result}\n{answer}\n").as_bytes());
    set_mtime(&path, 2_000.0);
    touch_wake(&s.dirs.app, 10.0);
    let turn = f.poll().status.unwrap();
    assert_eq!(
        (turn.state, turn.since),
        (LiveState::YourTurn, Some(2_000_000))
    );
    assert_eq!(f.doing(), "");
    // the log grows, the state stays: its start stays too
    append(&path, b"{}\n");
    set_mtime(&path, 3_000.0);
    touch_wake(&s.dirs.app, 20.0); // a time of its own: the wake fires (review FOL-7)
    assert!(f.poll().status.is_none());
}

/// What the hook does on Notification and Stop; `t` must differ from any earlier touch.
fn touch_wake(app: &Path, t: f64) {
    let wake = app.join("wake");
    std::fs::write(&wake, b"").unwrap();
    set_mtime(&wake, t);
}

#[test]
fn status_is_read_once_a_second_unless_woken() {
    // the follower's clock is stepped by hand: a slow machine cannot make it pass or fail
    use ccboard_core::follow::follower::STATUS_EVERY;
    use std::sync::{Arc, Mutex};
    let s = setup();
    let me = std::process::id();
    s.live_file(json!({"pid": me, "sessionId": "s1", "status": "busy"}));
    let now = Arc::new(Mutex::new(Duration::ZERO));
    let clock = now.clone();
    let mut f = Follower::new(s.session("mixed.jsonl"), &s.dirs, Options::default())
        .with_clock(Box::new(move || *clock.lock().unwrap()));
    let at = |t: Duration| *now.lock().unwrap() = t;
    assert_eq!(f.poll().status.unwrap().state, LiveState::Working);
    s.live_file(json!({"pid": me, "sessionId": "s1", "status": "idle"}));
    for ms in [0, 300, 999] {
        at(Duration::from_millis(ms));
        assert!(f.poll().status.is_none(), "{ms} ms: not read again");
    }
    touch_wake(&s.dirs.app, 10.0); // what the hook does on Notification and Stop
    assert_eq!(f.poll().status.unwrap().state, LiveState::YourTurn);
    // and without a wake, a second after the last read
    s.live_file(json!({"pid": me, "sessionId": "s1", "status": "busy"}));
    at(Duration::from_millis(1_500));
    assert!(
        f.poll().status.is_none(),
        "half a second after the wake's read"
    );
    at(Duration::from_millis(999) + STATUS_EVERY);
    assert_eq!(f.poll().status.unwrap().state, LiveState::Working);
}

#[test]
fn batches_carry_state_deltas() {
    let s = setup();
    let mut f = Follower::new(s.session("mixed.jsonl"), &s.dirs, Options::default());
    let batch = f.poll();
    assert!(batch.deltas.iter().any(|d| d.slice == "turns"));
    assert_eq!(f.state().turns.all().count(), 3);
}

#[test]
fn skipped_counts_reach_the_caller() {
    let s = setup();
    let mut f = Follower::new(s.session("drift.jsonl"), &s.dirs, Options::default());
    drain(&mut f);
    assert!(f.adapter().skipped().total() > 0);
}

#[test]
fn a_turn_is_read_again_from_where_it_starts() {
    // review.md B.7: the follower remembers where each turn starts; reading one turn
    // again gives exactly the events a reading from line 1 gives, and reads only it
    let s = setup();
    let path = s.tmp.join("three.jsonl");
    // three copies of the fixture, with their own call ids (a result pairs once)
    let fixture = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let copies: String = (0..3)
        .map(|k| fixture.replace("toolu_", &format!("toolu_{k}_")))
        .collect();
    std::fs::write(&path, &copies).unwrap();
    let size = copies.len() as u64;
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    drain(&mut f);
    let all = direct(&path);
    let turns = f.adapter().meta().turns;
    assert!(turns >= 6);
    for turn in 0..=turns {
        // rereads leave task lists out (review ADP-5)
        let want: Vec<Event> = all
            .iter()
            .filter(|e| e.turn == turn)
            .filter(|e| !matches!(e.body, ccboard_core::model::EventBody::TodoUpdate(_)))
            .cloned()
            .collect();
        let got = f.reread_turn(turn);
        assert_eq!(got.events, want, "turn {turn}");
    }
    let first = f.reread_turn(1);
    assert!(!first.events.is_empty());
    assert!(first.read < size / 3, "{} of {size} bytes", first.read);
    assert!(f.reread_turn(turns + 1).events.is_empty());
    // a follower that started at the end knows the turns before it too
    let mut tail = Follower::new(session_at(path.clone()), &s.dirs, Options { tail: true });
    drain(&mut tail);
    assert_eq!(tail.reread_turn(2).events, f.reread_turn(2).events);
}

#[test]
fn the_history_is_bounded_by_bytes_too() {
    // 9.7a: long outputs made 20,000 kept events hundreds of MB; at most 24 MB are kept,
    // the newest, and a dropped turn still comes back from the log
    use ccboard_core::follow::follower::{HISTORY_MAX, HISTORY_MAX_BYTES};
    let s = setup();
    let path = s.tmp.join("big.jsonl");
    let filler = "x".repeat(20 * 1024);
    let prompts = 1_600; // 1,600 events of 20 KB: about 32 MB
    let data: String = (0..prompts)
        .map(|i| {
            let text = format!("p{i} {filler}");
            format!(
                "{}\n",
                json!({"type": "user", "message": {"role": "user", "content": text}})
            )
        })
        .collect();
    std::fs::write(&path, data).unwrap();
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    drain(&mut f);
    let kept: Vec<Event> = f.history().cloned().collect();
    let bytes: usize = kept
        .iter()
        .map(|e| serde_json::to_string(e).unwrap().len())
        .sum();
    assert!(bytes <= HISTORY_MAX_BYTES, "{bytes} bytes kept");
    assert_eq!(bytes, f.kept_bytes());
    assert!(kept.len() < prompts && kept.len() < HISTORY_MAX);
    assert!(kept.len() > prompts / 2, "{} kept", kept.len());
    assert_eq!(f.kept(), kept.len());
    assert_eq!(f.dropped() as usize, prompts - kept.len());
    // the newest ones
    let all = direct(&path);
    assert_eq!(kept.last(), all.last());
    assert_eq!(kept, all[all.len() - kept.len()..].to_vec());
    // turn 1 is gone from the history and comes back from the log
    assert!(f.events_of_turn(1, None).is_none());
    let first = f.reread_turn(1);
    assert_eq!(first.events.len(), 1);
    assert_eq!(first.events, all[..1].to_vec());
    // a small session keeps every event
    let mut small = Follower::new(s.session("mixed.jsonl"), &s.dirs, Options::default());
    drain(&mut small);
    assert_eq!(small.dropped(), 0);
    assert_eq!(small.kept(), direct(&s.tmp.join("mixed.jsonl")).len());
}

#[test]
fn a_turn_whose_start_was_dropped_is_reread_from_the_log() {
    // review FOL-2: the ring drops event by event, so its oldest turn can lack its prompt
    // and first answers; `history` got that part as the whole turn
    use ccboard_core::model::EventBody;
    let s = setup();
    let path = s.tmp.join("big.jsonl");
    let data: String = (0..160)
        .flat_map(|t| {
            let prompt =
                json!({"type": "user", "message": {"role": "user", "content": format!("p{t}")}});
            let answers = (0..9).map(move |i| {
                json!({"type": "assistant", "message": {"role": "assistant", "content": [
                    {"type": "text", "text": format!("t{t} a{i} {}", "x".repeat(20 * 1024))}]}})
            });
            std::iter::once(prompt).chain(answers)
        })
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(&path, data).unwrap();
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    drain(&mut f);
    assert!(f.dropped() > 0);
    let front = f.history().next().unwrap().clone();
    assert!(
        !matches!(front.body, EventBody::UserPrompt(_)),
        "the test needs a turn cut in the middle"
    );
    // the hub's `history`: the kept events, else the turn read again from the log
    assert!(
        f.events_of_turn(front.turn, None).is_none(),
        "a part of turn {}",
        front.turn
    );
    let whole = f.reread_turn(front.turn).events;
    assert!(matches!(whole[0].body, EventBody::UserPrompt(_)));
    assert_eq!(whole.len(), 10);
    // the next turn is whole in the ring
    assert_eq!(
        f.events_of_turn(front.turn + 1, None).unwrap()[0].turn,
        front.turn + 1
    );
}

#[test]
fn a_resumed_session_is_found_after_its_process_died() {
    // review FOL-3: the reader kept the file it found while that said "dead", so after a
    // crash and `claude --resume` (a new <pid>.json, same session) it read not running
    let s = setup();
    let me = std::process::id();
    let sessions = s.dirs.claude.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let write = |name: &str, pid: u32, status: &str| {
        let body =
            json!({"pid": pid, "sessionId": "s", "status": status, "statusUpdatedAt": 1_000});
        std::fs::write(sessions.join(name), body.to_string()).unwrap();
    };
    let mut reader = StatusReader::new(&s.dirs, "s");
    write("1.json", me, "idle");
    assert_eq!(reader.read(LogFacts::default()).state, LiveState::YourTurn);
    write("1.json", 999_999_999, "idle"); // the process is gone, its file stays
    write("2.json", me, "busy"); // the resumed one
    let st = reader.read(LogFacts::default());
    assert_eq!(st.state, LiveState::Working, "{st:?}");
}

#[test]
fn a_reread_turn_is_the_live_turn() {
    // review ADP-5: the reread started from the turn's own first line, knowing no call
    // made before it: a result whose call came in the turn before (a prompt queued while
    // the call ran) had no tool, and a task update listed only "Task #N" placeholders
    use ccboard_core::model::EventBody;
    let s = setup();
    let path = s.tmp.join("queued.jsonl");
    let lines = [
        json!({"type": "user", "message": {"role": "user", "content": "plan it"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "c1", "name": "TaskCreate", "input": {"subject": "Write tests", "description": "d"}}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "c1", "content": "Task #1 created successfully: Write tests"}]},
            "toolUseResult": {"task": {"id": "1", "subject": "Write tests"}}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "b1", "name": "Bash", "input": {"command": "make test"}}]}}),
        // typed while make runs: turn 2 starts before the result
        json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": "also the docs"}}),
        json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "b1", "content": "ok"}]}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "u1", "name": "TaskUpdate", "input": {"taskId": "1", "status": "in_progress"}}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "u1", "content": "Updated task #1 status"}]}}),
        json!({"type": "user", "message": {"role": "user", "content": "go on"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "u2", "name": "TaskUpdate", "input": {"taskId": "1", "status": "completed"}}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "u2", "content": "Updated task #1 status"}]}}),
    ];
    let data: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&path, data).unwrap();
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    let live = drain(&mut f);
    for turn in [2, 3] {
        let want: Vec<Event> = live
            .iter()
            .filter(|e| e.turn == turn && !matches!(e.body, EventBody::TodoUpdate(_)))
            .cloned()
            .collect();
        assert!(want.len() >= 3, "turn {turn}: {want:?}");
        assert_eq!(f.reread_turn(turn).events, want, "turn {turn}");
    }
}

#[test]
fn a_reread_turn_knows_a_call_made_two_turns_before() {
    // review ADP-13: ADP-5's reread starts one turn back; with two prompts queued while a
    // call runs, its result lands two turns after the call, and the reread knew no call
    use ccboard_core::model::EventBody;
    let s = setup();
    let path = s.tmp.join("queued_twice.jsonl");
    let lines = [
        json!({"type": "user", "message": {"role": "user", "content": "test it"}}),
        json!({"type": "assistant", "timestamp": "2026-11-24T10:00:01.000Z", "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "b1", "name": "Bash", "input": {"command": "make test"}}]}}),
        // typed while make runs: turns 2 and 3 start before the result
        json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": "also the docs"}}),
        json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": "and the changelog"}}),
        json!({"type": "user", "timestamp": "2026-11-24T10:00:09.000Z", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "b1", "content": "ok"}]}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "text", "text": "done"}]}}),
    ];
    let data: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&path, data).unwrap();
    let mut f = Follower::new(session_at(path.clone()), &s.dirs, Options::default());
    let live = drain(&mut f);
    let want: Vec<Event> = live.iter().filter(|e| e.turn == 3).cloned().collect();
    let result = want
        .iter()
        .find_map(|e| match &e.body {
            EventBody::ToolResult(r) => Some(r),
            _ => None,
        })
        .expect("the result is in turn 3");
    assert_eq!(result.tool.as_deref(), Some("Bash"), "live: {want:?}");
    assert_eq!(f.reread_turn(3).events, want);
}

#[test]
fn the_newest_live_file_wins_by_updated_at_too() {
    // review FOL-15: files with `updatedAt` only (LOG_FORMAT's list) all ordered as 0, so
    // the reader kept whichever file the folder listed first
    let me = std::process::id();
    for (newer, older) in [("1.json", "2.json"), ("2.json", "1.json")] {
        let s = setup();
        let sessions = s.dirs.claude.join("sessions");
        let write = |name: &str, status: &str, at: u64| {
            let body = json!({"pid": me, "sessionId": "s", "status": status, "updatedAt": at});
            std::fs::write(sessions.join(name), body.to_string()).unwrap();
        };
        write(newer, "busy", 2_000);
        write(older, "idle", 1_000);
        let st = StatusReader::new(&s.dirs, "s").read(LogFacts::default());
        assert_eq!(st.state, LiveState::Working, "newest in {newer}");
    }
}

#[test]
fn catching_up_leaves_the_follower_as_polling_does() {
    // 9.7: the hub catches up with a new session through catch_up(), which keeps no
    // batch; the follower must end exactly where a loop of poll() ends it
    use ccboard_core::state::SLICES;
    for fixture in ["mixed.jsonl", "tasks.jsonl", "loops.jsonl", "agents.jsonl"] {
        let s = setup();
        let session = s.session(fixture);
        let small = |path: &Path, offset| Tailer::with_chunk(path, offset, 512);
        let mut polled = Follower::with_tailer(session.clone(), &s.dirs, Options::default(), small);
        while polled.replaying() {
            polled.poll();
        }
        let mut caught = Follower::with_tailer(session, &s.dirs, Options::default(), small);
        caught.catch_up();
        assert!(!caught.replaying());
        let kept = |f: &Follower| f.history().cloned().collect::<Vec<_>>();
        assert_eq!(kept(&caught), kept(&polled), "{fixture}: the ring");
        assert_eq!(
            (caught.dropped(), caught.kept_bytes()),
            (polled.dropped(), polled.kept_bytes())
        );
        for slice in SLICES {
            assert_eq!(
                caught.state().snapshot(slice),
                polled.state().snapshot(slice),
                "{fixture}: the {slice} slice"
            );
        }
        assert_eq!(
            caught.adapter().pending_ids(),
            polled.adapter().pending_ids(),
            "{fixture}"
        );
        assert_eq!(caught.turn_start(2), polled.turn_start(2), "{fixture}");
    }
}
