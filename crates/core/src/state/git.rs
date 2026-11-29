//! Git: branch, ahead/behind, uncommitted files (marking those Claude changed this
//! session) and the commits made during the session. Only read-only git commands run
//! (`rev-parse`, `status`, `log`), and only when the caller asks for a refresh.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde::Serialize;

use super::diff::{diffs_for, is_file_change};
use super::turns::normalize;
use super::{Delta, Slice, set};
use crate::model::{Event, EventBody, ToolCall};

/// Seconds between refreshes the caller should use.
pub const REFRESH_SECS: u64 = 5;
/// Commits listed.
pub const MAX_COMMITS: usize = 50;

/// One uncommitted file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dirty {
    /// The two-letter porcelain status (" M", "??", ...).
    pub status: String,
    /// The file (absolute).
    pub path: String,
    /// Claude changed it this session.
    pub claude: bool,
}

/// One commit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Commit {
    /// The short hash.
    pub hash: String,
    /// The commit time (ISO 8601).
    pub time: String,
    /// The subject line.
    pub subject: String,
    /// The `--shortstat` line.
    pub stat: String,
}

/// The git slice.
#[derive(Debug, Default, Serialize)]
pub struct Git {
    /// The folder is in a git repository (known after the first refresh).
    pub ok: bool,
    /// Why not, when not.
    pub error: String,
    /// The branch.
    pub branch: String,
    /// Commits ahead of the upstream.
    pub ahead: u64,
    /// Commits behind the upstream.
    pub behind: u64,
    /// Uncommitted files.
    pub dirty: Vec<Dirty>,
    /// Commits since the session started.
    pub commits: Vec<Commit>,
    #[serde(skip)]
    changed: BTreeSet<String>,
    #[serde(skip)]
    pending: std::collections::HashMap<String, ToolCall>,
    /// Commits are listed from this time on (the session's first timestamp).
    #[serde(skip)]
    pub since: Option<String>,
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    // `git status` may refresh and rewrite the index (taking index.lock) unless told not
    // to: that is a write, and it can make a git command Claude runs at the same moment fail
    let out = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

impl Git {
    /// Read git's view of `root` now (runs read-only git commands).
    pub fn refresh(&mut self, root: &Path) -> Vec<Delta> {
        let Some(top) = git(root, &["rev-parse", "--show-toplevel"]) else {
            self.ok = false;
            self.error = "not a git repository".into();
            return vec![set(Self::NAME, &*self)];
        };
        let top = top.trim().to_string();
        (self.ok, self.error) = (true, String::new());
        self.read_branch(root);
        self.dirty = self.read_dirty(root, &top);
        self.commits = self.read_commits(root);
        vec![set(Self::NAME, &*self)]
    }

    fn read_branch(&mut self, root: &Path) {
        let header = git(root, &["status", "--porcelain=v2", "--branch", "-z"]).unwrap_or_default();
        (self.ahead, self.behind) = (0, 0);
        for entry in header.split('\0') {
            if let Some(head) = entry.strip_prefix("# branch.head ") {
                self.branch = head.to_string();
            } else if let Some(ab) = entry.strip_prefix("# branch.ab ") {
                let mut parts = ab
                    .split(' ')
                    .map(|n| n.trim_start_matches(['+', '-']).parse().unwrap_or(0));
                (self.ahead, self.behind) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            }
        }
    }

    fn read_dirty(&self, root: &Path, top: &str) -> Vec<Dirty> {
        let status = git(root, &["status", "--porcelain", "-z"]).unwrap_or_default();
        let entries = status.split('\0').filter(|e| e.len() > 3);
        let dirty = |e: &str| {
            let path = normalize(&format!("{top}/{}", &e[3..]));
            Dirty {
                status: e[..2].to_string(),
                claude: self.changed.contains(&path),
                path,
            }
        };
        entries.map(dirty).collect()
    }

    fn read_commits(&self, root: &Path) -> Vec<Commit> {
        let n = MAX_COMMITS.to_string();
        let mut args = vec!["log", "--format=%h%x1f%cI%x1f%s", "--shortstat", "-n", &n];
        let since = self.since.as_ref().map(|s| format!("--since={s}"));
        if let Some(since) = &since {
            args.push(since);
        }
        let log = git(root, &args).unwrap_or_default();
        let mut commits: Vec<Commit> = Vec::new();
        for line in log.lines() {
            let parts: Vec<&str> = line.splitn(3, '\u{1f}').collect();
            if let [hash, time, subject] = parts[..] {
                commits.push(Commit {
                    hash: hash.into(),
                    time: time.into(),
                    subject: subject.into(),
                    stat: String::new(),
                });
            } else if let (false, Some(last)) = (line.trim().is_empty(), commits.last_mut()) {
                last.stat = line.trim().to_string();
            }
        }
        commits
    }
}

impl Slice for Git {
    const NAME: &'static str = "git";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        if self.since.is_none() {
            self.since = event.ts.clone();
        }
        match &event.body {
            EventBody::ToolCall(c) => {
                self.pending.insert(c.id.clone(), c.clone());
                Vec::new()
            }
            EventBody::ToolResult(r) => {
                let Some(call) = self.pending.remove(&r.tool_use_id) else {
                    return Vec::new();
                };
                if r.is_error || !is_file_change(&call, Some(r)) {
                    return Vec::new();
                }
                let mut changed = false;
                for d in diffs_for(&call, Some(r)) {
                    let path = normalize(&d.path);
                    changed |= self.changed.insert(path.clone());
                    for f in self.dirty.iter_mut().filter(|f| f.path == path) {
                        f.claude = true;
                    }
                }
                if changed {
                    vec![set(Self::NAME, &*self)]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }
}
