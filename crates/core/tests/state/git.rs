use std::path::Path;
use std::process::Command;

use ccboard_core::state::Slice;
use serde_json::json;

use super::{common::TempDir, events_of};

fn run(dir: &Path, args: &[&str]) {
    // commits get a fixed date, never the clock's
    let ok = Command::new("git")
        .env("GIT_COMMITTER_DATE", "2025-12-01T10:00:00Z")
        .env("GIT_AUTHOR_DATE", "2025-12-01T10:00:00Z")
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

/// A repository with one commit of `files` (path, content), user configured.
fn repo(root: &Path, files: &[(&str, &str)]) {
    std::fs::create_dir_all(root).unwrap();
    run(root, &["init", "-q", "-b", "main"]);
    run(root, &["config", "user.email", "t@example.com"]);
    run(root, &["config", "user.name", "T"]);
    for (path, text) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    run(root, &["add", "."]);
    run(root, &["commit", "-q", "-m", "first"]);
}

fn rows(state: &ccboard_core::state::State) -> Vec<(String, String)> {
    state
        .git
        .dirty
        .iter()
        .map(|d| {
            let name = d.path.rsplit_once("/repo/").map_or(&*d.path, |(_, p)| p);
            (d.status.clone(), name.to_string())
        })
        .collect()
}

#[test]
fn a_staged_rename_is_one_row_even_of_a_non_ascii_file() {
    // review STA-1: `-z` v1 writes a rename as `R  to\0from\0`; the from path was read as
    // an entry of its own, and slicing `日本.txt` at byte 2 panicked inside the hub's tick
    let tmp = TempDir::new();
    let root = tmp.0.join("repo");
    repo(&root, &[("日本.txt", "a\n"), ("src/old.rs", "b\n")]);
    run(&root, &["mv", "日本.txt", "b.txt"]);
    run(&root, &["mv", "src/old.rs", "new.rs"]);
    let mut state = ccboard_core::state::State::default();
    state.git.refresh(&root);
    assert!(state.git.ok);
    assert_eq!(
        rows(&state),
        [
            ("R ".into(), "b.txt".into()),
            ("R ".into(), "new.rs".into())
        ]
    );
}

#[test]
fn paths_with_spaces_and_every_kind_of_entry() {
    let tmp = TempDir::new();
    let root = tmp.0.join("repo");
    repo(&root, &[("a b.txt", "a\n"), ("sub/c d.txt", "c\n")]);
    std::fs::write(root.join("a b.txt"), "changed\n").unwrap();
    std::fs::write(root.join("sub/c d.txt"), "staged\n").unwrap();
    run(&root, &["add", "sub/c d.txt"]);
    std::fs::write(root.join("new file.txt"), "n\n").unwrap();
    let mut state = ccboard_core::state::State::default();
    state.git.refresh(&root);
    assert_eq!(
        rows(&state),
        [
            (" M".into(), "a b.txt".into()),
            ("M ".into(), "sub/c d.txt".into()),
            ("??".into(), "new file.txt".into()),
        ]
    );
}

#[test]
fn ahead_and_behind_the_upstream() {
    let tmp = TempDir::new();
    let root = tmp.0.join("repo");
    repo(&root, &[("a.txt", "a\n")]);
    // a local branch as the upstream: two commits there, one here
    run(&root, &["branch", "up"]);
    run(&root, &["branch", "--set-upstream-to=up"]);
    for (branch, msgs) in [("up", &["u1", "u2"][..]), ("main", &["m1"][..])] {
        run(&root, &["checkout", "-q", branch]);
        for m in msgs {
            run(&root, &["commit", "-q", "--allow-empty", "-m", m]);
        }
    }
    let mut state = ccboard_core::state::State::default();
    state.git.refresh(&root);
    assert_eq!(state.git.branch, "main");
    assert_eq!((state.git.ahead, state.git.behind), (1, 2));
    assert!(state.git.dirty.is_empty());
}

#[cfg(unix)]
#[test]
fn a_refresh_runs_no_program_the_repository_names() {
    // review STA-14: `core.fsmonitor` (and hooks) name programs git runs; a session in a
    // freshly cloned repository must not have ccboard run them every 2 s
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new();
    let root = tmp.0.join("repo");
    repo(&root, &[("a.txt", "a\n")]);
    let marker = tmp.0.join("ran");
    let script = tmp.0.join("monitor.sh");
    std::fs::write(
        &script,
        format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    run(
        &root,
        &["config", "core.fsmonitor", script.to_str().unwrap()],
    );
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    let mut state = ccboard_core::state::State::default();
    state.git.refresh(&root);
    assert!(state.git.ok);
    assert!(!marker.exists(), "git ran the repository's fsmonitor");
}

#[test]
fn a_thousand_dirty_files_at_most() {
    // review STA-2: the list went out whole on every refresh; the pane shows 80 rows
    let tmp = TempDir::new();
    let root = tmp.0.join("repo");
    repo(&root, &[("a.txt", "a\n")]);
    for i in 0..1_005 {
        std::fs::write(root.join(format!("n{i:04}.txt")), "n\n").unwrap();
    }
    // Claude wrote the last one: it stays in the list past the cap
    let last = root.join("n1004.txt").to_string_lossy().into_owned();
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "write"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "w1", "name": "Write", "input": {"file_path": last, "content": "n\n"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "w1", "content": "ok"}]}, "toolUseResult": {"filePath": last}}),
    ]);
    let mut state = ccboard_core::state::State::default();
    state.apply_all(&events);
    state.git.refresh(&root);
    assert_eq!(state.git.dirty.len(), 1_000);
    assert_eq!(state.git.dirty_count, 1_005);
    assert!(state.git.dirty[0].path.ends_with("/n1004.txt") && state.git.dirty[0].claude);
    assert!(state.git.dirty[1].path.ends_with("/n0000.txt"));
}

#[test]
fn commits_since_the_session_started_and_unicode_paths() {
    // review STA-17: no test covered `since` or a non-ASCII path that is not a rename
    let tmp = TempDir::new();
    let root = tmp.0.join("repo");
    repo(&root, &[("café.md", "a\n")]);
    for (date, msg) in [
        ("2026-01-01T10:00:00Z", "before"),
        ("2026-06-01T10:00:00Z", "during"),
    ] {
        let ok = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["commit", "-q", "--allow-empty", "-m", msg])
            .env("GIT_COMMITTER_DATE", date)
            .env("GIT_AUTHOR_DATE", date)
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }
    std::fs::write(root.join("café.md"), "b\n").unwrap();
    std::fs::write(root.join("日本 語.txt"), "n\n").unwrap();
    let mut state = ccboard_core::state::State::default();
    state.git.since = Some("2026-03-01T00:00:00.000Z".into());
    state.git.refresh(&root);
    let subjects: Vec<&str> = state
        .git
        .commits
        .iter()
        .map(|c| c.subject.as_str())
        .collect();
    assert_eq!(subjects, ["during"]);
    assert_eq!(
        rows(&state),
        [
            (" M".into(), "café.md".into()),
            ("??".into(), "日本 語.txt".into())
        ]
    );
}
