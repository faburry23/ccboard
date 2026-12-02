//! The tailer, ported from the reference's tests.

mod common;

use ccboard_core::follow::tailer::{Tailer, end_offset};
use common::{TempDir, append};

#[test]
fn missing_file_yields_nothing() {
    let dir = TempDir::new();
    let mut t = Tailer::new(&dir.join("nope.jsonl"), 0);
    assert!(t.poll().is_empty());
    assert_eq!(t.offset, 0);
}

#[test]
fn only_complete_lines() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"{\"a\":1}\n{\"b\":");
    let mut t = Tailer::new(&p, 0);
    assert_eq!(t.poll(), [b"{\"a\":1}\n".to_vec()]);
    assert_eq!(t.offset, 8);
    assert!(t.poll().is_empty(), "the partial line stays buffered");
    append(&p, b"2}\n");
    assert_eq!(t.poll(), [b"{\"b\":2}\n".to_vec()]);
    assert_eq!(t.offset, std::fs::metadata(&p).unwrap().len());
}

#[test]
fn returns_raw_bytes_for_byte_exact_mirroring() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    let data = "{\"t\":\"héllo — ünïcode\"}\n".as_bytes();
    append(&p, &data[..9]); // split inside a multibyte character
    let mut t = Tailer::new(&p, 0);
    assert!(t.poll().is_empty());
    append(&p, &data[9..]);
    assert_eq!(t.poll().concat(), data);
}

#[test]
fn start_offset() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"one\ntwo\n");
    assert_eq!(Tailer::new(&p, 4).poll(), [b"two\n".to_vec()]);
}

#[test]
fn malformed_lines_pass_through_untouched() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"not json\n\n{}\n");
    let lines = Tailer::new(&p, 0).poll();
    assert_eq!(
        lines,
        [b"not json\n".to_vec(), b"\n".to_vec(), b"{}\n".to_vec()]
    );
}

#[test]
fn truncation_restarts_from_zero() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"one\ntwo\n");
    let mut t = Tailer::new(&p, 0);
    t.poll();
    std::fs::write(&p, b"x\n").unwrap();
    assert_eq!(t.poll(), [b"x\n".to_vec()]);
    assert!(t.reset);
}

#[test]
fn replaced_file_restarts_from_zero() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"one\ntwo\nthree\n");
    let mut t = Tailer::new(&p, 0);
    t.poll();
    let new = dir.join("new.jsonl");
    std::fs::write(&new, b"a\nb\nc\nd\ne\n").unwrap(); // larger than the old one
    std::fs::rename(&new, &p).unwrap();
    let lines = t.poll();
    assert_eq!(lines.concat(), b"a\nb\nc\nd\ne\n");
    assert!(t.reset);
}

#[test]
fn large_file_is_read_in_chunks() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    let lines: Vec<Vec<u8>> = (0..20).map(|i| format!("line{i}\n").into_bytes()).collect();
    append(&p, &lines.concat());
    let mut t = Tailer::with_chunk(&p, 0, 10);
    let mut got = Vec::new();
    for _ in 0..100 {
        got.extend(t.poll());
        if !t.more {
            break;
        }
    }
    assert_eq!(got, lines);
}

#[test]
fn a_log_that_vanishes_mid_read_leaves_nothing_more() {
    // review 2026-12-02: the follower reads on while `more` is set; a log removed between
    // two chunks (its folder deleted during a replay) must not keep it reading forever
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    let lines: Vec<Vec<u8>> = (0..20).map(|i| format!("line{i}\n").into_bytes()).collect();
    append(&p, &lines.concat());
    let mut t = Tailer::with_chunk(&p, 0, 10);
    t.poll();
    assert!(t.more, "more chunks to read");
    std::fs::remove_file(&p).unwrap();
    assert!(t.poll().is_empty());
    assert!(!t.more, "nothing more while the file is gone");
}

#[test]
fn end_offset_is_after_the_last_complete_line() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"one\ntwo\nthr");
    assert_eq!(end_offset(&p), 8);
    assert_eq!(end_offset(&dir.join("missing")), 0);
}

#[test]
fn a_paced_replay_keeps_offsets_not_lines() {
    // review.md B.6: 50,000 fixture lines at speed 0 come out byte for byte, while the
    // tailer keeps only (time, offset, length) per line, never the bytes
    let dir = TempDir::new();
    let p = dir.join("big.jsonl");
    let fixture = std::fs::read(common::fixtures().join("mixed.jsonl")).unwrap();
    let lines: Vec<&[u8]> = fixture
        .split_inclusive(|b| *b == b'\n')
        .filter(|l| l.ends_with(b"\n"))
        .collect();
    let mut data = Vec::new();
    let mut want = Vec::new();
    for i in 0..50_000 {
        let line = lines[i % lines.len()];
        data.extend_from_slice(line);
        want.push(line.to_vec());
    }
    append(&p, &data);
    let mut t = Tailer::paced(&p, 0.0);
    let resident = t.paced_resident_bytes().unwrap();
    assert!(resident < 10 << 20, "{resident} bytes kept");
    assert!(
        resident < data.len() / 10,
        "{resident} of {} bytes",
        data.len()
    );
    let mut got = Vec::new();
    for _ in 0..10_000 {
        got.extend(t.poll());
        if !t.more {
            break;
        }
    }
    assert_eq!(got.len(), want.len());
    assert!(got == want, "the lines differ from the file");
    assert_eq!(t.offset, data.len() as u64);
    assert_eq!(t.replay_state(), Some((false, true)));
    assert_eq!(t.paced_resident_bytes(), Some(0));
}

#[test]
fn a_paced_replay_gives_lines_by_their_time() {
    // the time comes from a scan for the "timestamp" key, spaced or not; a key inside a
    // string (escaped quotes) is not one; a line without one goes with the line before
    let dir = TempDir::new();
    let p = dir.join("t.jsonl");
    append(
        &p,
        concat!(
            "{\"timestamp\":\"2026-11-24T10:00:00.000Z\",\"a\":1}\n",
            "{\"text\":\"say \\\"timestamp\\\":\\\"2030-01-01T00:00:00Z\\\"\",\"b\":2}\n",
            "{\"x\":{\"y\":1}, \"timestamp\" : \"2026-11-24T10:01:40.000Z\"}\n",
            "{\"no\":\"time\"}\n",
            "partial"
        )
        .as_bytes(),
    );
    // 100 times faster: the first two lines are due at once; the spaced one 100 s later
    // is a second of replay, and the line without a time goes with it. Lines are gathered
    // until they are there, whatever a slow machine does to the timing (review FOL-7); a
    // time read from inside a string (2030) would hold the second line back for years
    let mut t = Tailer::paced(&p, 100.0);
    let mut got: Vec<Vec<u8>> = Vec::new();
    let wait = std::time::Duration::from_secs(5);
    common::wait_until(
        || {
            got.extend(t.poll());
            got.len() >= 2
        },
        wait,
        "the first two lines",
    );
    assert!(got[1].starts_with(b"{\"text\""));
    common::wait_until(
        || {
            got.extend(t.poll());
            got.len() >= 4
        },
        wait,
        "the spaced line and the one without a time",
    );
    assert_eq!(got.len(), 4);
    assert_eq!(got[3], b"{\"no\":\"time\"}\n".to_vec());
    assert_eq!(
        t.replay_state(),
        Some((false, true)),
        "the partial line is not given"
    );
}
