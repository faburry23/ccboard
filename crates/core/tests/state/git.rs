use std::path::Path;
use std::process::Command;

use ccboard_core::state::Slice;
use serde_json::json;

use super::{common::TempDir, events_of};

fn run(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn branch_dirty_files_and_commits() {
    let tmp = TempDir::new();
    let root = tmp.0.as_path();
    run(root, &["init", "-q", "-b", "main"]);
    run(root, &["config", "user.email", "t@example.com"]);
    run(root, &["config", "user.name", "T"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    run(root, &["add", "a.txt"]);
    run(root, &["commit", "-q", "-m", "first"]);
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    std::fs::write(root.join("b.txt"), "new\n").unwrap();
    let a = root.join("a.txt").to_string_lossy().into_owned();
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "edit a"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "e1", "name": "Edit", "input": {"file_path": a, "old_string": "one", "new_string": "two"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "e1", "content": "ok"}]}, "toolUseResult": {"filePath": a}}),
    ]);
    let mut state = ccboard_core::state::State::default();
    state.apply_all(&events);
    let deltas = state.git.refresh(root);
    assert_eq!(deltas.len(), 1);
    let g = &state.git;
    assert!(g.ok);
    assert_eq!(g.branch, "main");
    let dirty: Vec<(&str, bool)> = g
        .dirty
        .iter()
        .map(|d| (d.status.as_str(), d.claude))
        .collect();
    assert_eq!(dirty, [(" M", true), ("??", false)]);
    assert_eq!(g.commits.len(), 1);
    assert_eq!(g.commits[0].subject, "first");
    assert!(g.commits[0].stat.contains("1 file changed"));
    assert!(g.snapshot()["dirty"].is_array());
}

#[test]
fn not_a_repository() {
    let tmp = TempDir::new();
    let mut state = ccboard_core::state::State::default();
    state.git.refresh(&tmp.0);
    assert!(!state.git.ok);
    assert_eq!(state.git.error, "not a git repository");
}

#[test]
fn refresh_never_rewrites_the_index() {
    let tmp = TempDir::new();
    let root = tmp.0.as_path();
    run(root, &["init", "-q", "-b", "main"]);
    run(root, &["config", "user.email", "t@example.com"]);
    run(root, &["config", "user.name", "T"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    run(root, &["add", "a.txt"]);
    run(root, &["commit", "-q", "-m", "first"]);
    // same content, new file times: a plain `git status` would refresh the index
    let index = root.join(".git/index");
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    std::fs::File::options()
        .write(true)
        .open(&index)
        .unwrap()
        .set_modified(old)
        .unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    let mut state = ccboard_core::state::State::default();
    state.git.refresh(root);
    let after = std::fs::metadata(&index).unwrap().modified().unwrap();
    assert_eq!(after, old, "the index was written");
}
