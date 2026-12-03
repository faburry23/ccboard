//! Git: branch, ahead/behind, uncommitted files (marking those Claude changed this
//! session) and the commits made during the session. Only read-only git commands run
//! (`rev-parse`, `status`, `log`), and only when the caller asks for a refresh (the hub:
//! after a tool result, at most every `GIT_EVERY`).

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde::Serialize;

use super::diff::{diffs_for, is_file_change};
use super::turns::normalize;
use super::{Delta, Slice, set};
use crate::model::{Event, EventBody, ToolCall};

/// Commits listed.
pub const MAX_COMMITS: usize = 50;
/// Uncommitted files listed; `dirty_count` has them all (review STA-2).
pub const MAX_DIRTY: usize = 1_000;
/// A git command running longer is killed, and that refresh reads nothing.
pub const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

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
    /// Uncommitted files, at most `MAX_DIRTY`: past that, those Claude changed first.
    pub dirty: Vec<Dirty>,
    /// Uncommitted files in all.
    pub dirty_count: usize,
    /// Commits since the session started.
    pub commits: Vec<Commit>,
    #[serde(skip)]
    changed: BTreeSet<String>,
    /// Calls that may change files, waiting for their result, with their turn.
    #[serde(skip)]
    pending: std::collections::HashMap<String, (ToolCall, u32)>,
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

/// Run `cmd` and read its stdout; `None` when it fails to start or runs past `limit`
/// (it is killed then).
fn output_within(
    mut cmd: Command,
    limit: std::time::Duration,
) -> Option<(std::process::ExitStatus, Vec<u8>)> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    // stdout is read on its own thread, so a full pipe never blocks the child
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    match rx.recv_timeout(limit) {
        Ok(buf) => child.wait().ok().map(|status| (status, buf)),
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = command(root);
    cmd.args(args);
    let (status, stdout) = output_within(cmd, GIT_TIMEOUT)?;
    status
        .success()
        .then(|| String::from_utf8_lossy(&stdout).into_owned())
}

/// What one refresh read from git: no `&Git` needed, so it runs on a worker while the
/// hub goes on (review PRO-6 = STA-2), and [`Git::apply_read`] then matches it with the files
/// Claude changed.
#[derive(Debug, Default)]
pub struct GitRead {
    /// `None`: not a git repository.
    top: Option<String>,
    branch: Option<String>,
    ahead: u64,
    behind: u64,
    /// (two-letter status, absolute path), in git's order.
    dirty: Vec<(String, String)>,
    commits: Vec<Commit>,
}

impl GitRead {
    /// Read git's view of `root` now (runs read-only git commands); commits from
    /// `since` on.
    pub fn read(root: &Path, since: Option<&str>) -> Self {
        let Some(top) = git(root, &["rev-parse", "--show-toplevel"]) else {
            return Self::default();
        };
        let top = top.trim().to_string();
        let mut read = Self::default();
        read.read_status(root, &top);
        read.commits = read_commits(root, since);
        read.top = Some(top);
        read
    }

    /// Branch, ahead/behind and the uncommitted files, from one
    /// `status --porcelain=v2 --branch -z`. Its records are `# branch.<key> <value>`,
    /// `1 XY <6 fields> path`, `2 XY <7 fields> path` followed by the old path as a field
    /// of its own, `u XY <8 fields> path` and `? path`; paths are relative to the top.
    fn read_status(&mut self, root: &Path, top: &str) {
        let status = git(root, &["status", "--porcelain=v2", "--branch", "-z"]).unwrap_or_default();
        let dirty =
            |status: &str, path: &str| (status.to_string(), normalize(&format!("{top}/{path}")));
        let mut fields = status.split('\0');
        while let Some(entry) = fields.next() {
            if let Some(head) = entry.strip_prefix("# branch.head ") {
                self.branch = Some(head.to_string());
            } else if let Some(ab) = entry.strip_prefix("# branch.ab ") {
                let mut parts = ab
                    .split(' ')
                    .map(|n| n.trim_start_matches(['+', '-']).parse().unwrap_or(0));
                (self.ahead, self.behind) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            } else if let Some(path) = entry.strip_prefix("? ") {
                self.dirty.push(dirty("??", path));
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
                    self.dirty.push(dirty(&xy.replace('.', " "), path));
                }
            }
        }
    }
}

fn read_commits(root: &Path, since: Option<&str>) -> Vec<Commit> {
    let n = MAX_COMMITS.to_string();
    let mut args = vec!["log", "--format=%h%x1f%cI%x1f%s", "--shortstat", "-n", &n];
    let since = since.map(|s| format!("--since={s}"));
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

impl Git {
    /// Calls kept while they wait for their result (tests).
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Read git's view of `root` now (runs read-only git commands) and apply it.
    pub fn refresh(&mut self, root: &Path) -> Vec<Delta> {
        let read = GitRead::read(root, self.since.as_deref());
        self.apply_read(read)
    }

    /// What a [`GitRead`] found, with the files Claude changed marked.
    pub fn apply_read(&mut self, read: GitRead) -> Vec<Delta> {
        if read.top.is_none() {
            self.ok = false;
            self.error = "not a git repository".into();
            return vec![set(Self::NAME, &*self)];
        }
        (self.ok, self.error) = (true, String::new());
        if let Some(branch) = read.branch {
            self.branch = branch;
        }
        (self.ahead, self.behind) = (read.ahead, read.behind);
        self.dirty = read
            .dirty
            .into_iter()
            .map(|(status, path)| Dirty {
                status,
                claude: self.changed.contains(&path),
                path,
            })
            .collect();
        self.dirty_count = self.dirty.len();
        if self.dirty.len() > MAX_DIRTY {
            // a stable sort: git's order within each group
            self.dirty.sort_by_key(|d| !d.claude);
            self.dirty.truncate(MAX_DIRTY);
        }
        self.commits = read.commits;
        vec![set(Self::NAME, &*self)]
    }
}

impl Slice for Git {
    const NAME: &'static str = "git";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        if self.since.is_none() {
            self.since = event.ts.clone();
        }
        match &event.body {
            // only a call that can change files matters here (review STA-12)
            EventBody::ToolCall(c)
                if c.name == "Bash" || super::diff::EDIT_TOOLS.contains(&c.name.as_str()) =>
            {
                self.pending.insert(c.id.clone(), (c.clone(), event.turn));
                Vec::new()
            }
            EventBody::UserPrompt(_) => {
                self.pending
                    .retain(|_, (_, t)| super::still_pending(*t, event.turn));
                Vec::new()
            }
            EventBody::ToolResult(r) => {
                let Some((call, _)) = self.pending.remove(&r.tool_use_id) else {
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_command_past_its_limit_is_killed() {
        // review STA-2: a hung git (a network mount, a huge repository) held the hub
        let mut slow = Command::new("sleep");
        slow.arg("5");
        let out = output_within(slow, std::time::Duration::from_millis(100));
        assert!(out.is_none(), "a hung git was not killed: {out:?}");
        let mut quick = Command::new("echo");
        quick.arg("hi");
        let (status, stdout) = output_within(quick, std::time::Duration::from_secs(60)).unwrap();
        assert!(status.success());
        assert_eq!(stdout, b"hi\n");
    }
}
