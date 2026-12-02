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

/// A git command in `root` that writes nothing and runs nothing the repository names.
pub(crate) fn command(root: &Path) -> Command {
    let mut git = Command::new("git");
    // `git status` may refresh and rewrite the index (taking index.lock) unless told not
    // to: that is a write, and it can make a git command Claude runs at the same moment fail
    git.env("GIT_OPTIONAL_LOCKS", "0");
    // and the repository's config may name programs git runs (`core.fsmonitor`, hooks):
    // a session may be in a freshly cloned repository, so none of them run (review STA-14)
    git.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
    ]);
    git.arg("-C").arg(root);
    git
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = command(root).args(args).output().ok()?;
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
        self.read_status(root, &top);
        self.commits = self.read_commits(root);
        vec![set(Self::NAME, &*self)]
    }

    /// Branch, ahead/behind and the uncommitted files, from one
    /// `status --porcelain=v2 --branch -z`. Its records are `# branch.<key> <value>`,
    /// `1 XY <6 fields> path`, `2 XY <7 fields> path` followed by the old path as a field
    /// of its own, `u XY <8 fields> path` and `? path`; paths are relative to the top.
    fn read_status(&mut self, root: &Path, top: &str) {
        let status = git(root, &["status", "--porcelain=v2", "--branch", "-z"]).unwrap_or_default();
        (self.ahead, self.behind) = (0, 0);
        self.dirty.clear();
        let mut fields = status.split('\0');
        while let Some(entry) = fields.next() {
            if let Some(head) = entry.strip_prefix("# branch.head ") {
                self.branch = head.to_string();
            } else if let Some(ab) = entry.strip_prefix("# branch.ab ") {
                let mut parts = ab
                    .split(' ')
                    .map(|n| n.trim_start_matches(['+', '-']).parse().unwrap_or(0));
                (self.ahead, self.behind) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            } else if let Some(path) = entry.strip_prefix("? ") {
                self.push_dirty("??", top, path);
            } else {
                // the number of space-separated fields before the path, by record type
                let before = match entry.split(' ').next() {
                    Some("1") => 8,
                    Some("2") => 9,
                    Some("u") => 10,
                    _ => continue,
                };
                if entry.starts_with('2') {
                    fields.next(); // the old path: not a row of its own
                }
                let mut parts = entry.splitn(before + 1, ' ');
                let xy = parts.nth(1).unwrap_or("");
                if let Some(path) = parts.nth(before - 2) {
                    self.push_dirty(&xy.replace('.', " "), top, path);
                }
            }
        }
    }

    fn push_dirty(&mut self, status: &str, top: &str, path: &str) {
        let path = normalize(&format!("{top}/{path}"));
        self.dirty.push(Dirty {
            status: status.to_string(),
            claude: self.changed.contains(&path),
            path,
        });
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
