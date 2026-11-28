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
fn end_offset_is_after_the_last_complete_line() {
    let dir = TempDir::new();
    let p = dir.join("s.jsonl");
    append(&p, b"one\ntwo\nthr");
    assert_eq!(end_offset(&p), 8);
    assert_eq!(end_offset(&dir.join("missing")), 0);
}
