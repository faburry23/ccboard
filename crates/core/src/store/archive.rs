//! The archive: a byte-for-byte copy of each session log, so it outlives Claude Code's
//! cleanup (port of the reference's `recorder.py` and archive retention).
//!
//! - `<app dir>/archive/<id>.jsonl`: the mirror of the log
//! - `<app dir>/archive/<id>.meta.json`: project, times, version, turns
//! - `<app dir>/archive/<id>/tool-results/`: copies of spilled large outputs
//! - `<app dir>/archive/<id>/tasks/`: copies of background-task output files
//! - `<app dir>/archive/<id>.lock`: held by the one process that records
//!
//! The archive is only appended to, and only while it is still a prefix of the log; if
//! the log shrinks, is replaced or no longer matches, recording stops and the archive
//! stays as it is.

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::json;

use super::index::Indexer;
use crate::adapter::Adapter;
use crate::adapter::claude::ClaudeAdapter;
use crate::model::{Event, EventBody};
use crate::paths::{mtime, now_secs};
use crate::watch::Watchers;

/// The most bytes copied per poll, unless one line is longer.
pub const CHUNK: usize = 8 * 1024 * 1024;
/// The longest line copied (pasted images, a huge inlined result); past it recording
/// stops with a reason (review STO-7).
pub const MAX_LINE: usize = 256 * 1024 * 1024;
/// Bytes at the end of the archive compared with the log before appending.
pub const CHECK_BYTES: u64 = 4096;
/// Time between attempts to take over the lock.
pub const RETRY_LOCK: Duration = Duration::from_secs(2);
/// An archive updated more recently than this is never removed.
pub const KEEP_HOURS: f64 = 24.0;

/// The `.jsonl` files in an archive folder.
pub fn archived_logs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut logs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    logs.sort();
    logs
}

/// Copies one session's log into the archive and feeds the indexer.
pub struct Recorder {
    source: PathBuf,
    session_id: String,
    dir: PathBuf,
    archive: PathBuf,
    /// This process holds the lock and records.
    pub owner: bool,
    /// Why recording stopped, when it did.
    pub stopped: Option<String>,
    lock: Option<File>,
    next_try: Option<Instant>,
    next_copies: Option<Instant>,
    adapter: ClaudeAdapter,
    watchers: Watchers,
    indexer: Indexer,
    task_files: BTreeSet<PathBuf>,
    /// A line longer than [`CHUNK`] was met and logged (once).
    long_line_seen: bool,
    /// "Another records this session" was logged (once: it is tried every 2 s, and the
    /// owner's log filled with it; owner's note 30).
    busy_said: bool,
}

impl Recorder {
    /// A recorder for the log at `source` into the archive folder `dir`.
    pub fn new(source: &Path, session_id: &str, dir: &Path) -> Self {
        let archive = dir.join(format!("{session_id}.jsonl"));
        let mut indexer = Indexer::new(session_id);
        indexer.set_archive(&archive);
        Self {
            source: source.to_path_buf(),
            session_id: session_id.to_string(),
            dir: dir.to_path_buf(),
            archive,
            owner: false,
            stopped: None,
            lock: None,
            busy_said: false,
            next_try: None,
            next_copies: None,
            adapter: ClaudeAdapter::new(),
            watchers: Watchers::default(),
            indexer,
            task_files: BTreeSet::new(),
            long_line_seen: false,
        }
    }

    /// Index rows waiting for a database (texts and findings).
    pub fn pending_rows(&self) -> usize {
        self.indexer.pending_rows()
    }

    /// The archive file.
    pub fn archive(&self) -> &Path {
        &self.archive
    }

    /// Copy what is new; returns the bytes appended (0 when another process records).
    pub fn poll(&mut self, conn: Option<&Connection>) -> u64 {
        if self.stopped.is_some() || !self.take_lock(conn) {
            return 0;
        }
        let n = self.copy(conn).unwrap_or_else(|e| {
            tracing::warn!(session = %self.session_id, error = %e, "archive: copying the log failed");
            0
        });
        if self.next_copies.is_none_or(|t| Instant::now() >= t) {
            self.next_copies = Some(Instant::now() + Duration::from_secs(5));
            self.copy_tool_results();
            self.copy_task_outputs();
        }
        if n > 0 {
            self.write_meta();
        }
        n
    }

    /// The lock is not held, recording has not stopped, and it is time to try for it: the
    /// hub then calls [`Recorder::take_over`] on a worker (review STO-6).
    pub fn may_take_over(&self) -> bool {
        !self.owner && self.stopped.is_none() && self.next_try.is_none_or(|t| Instant::now() >= t)
    }

    /// Take the archive's lock when free, and re-read what is archived (slow for a big
    /// archive: never under the hub's lock). True when this recorder holds it.
    pub fn take_over(&mut self, conn: Option<&Connection>) -> bool {
        self.take_lock(conn)
    }

    fn take_lock(&mut self, conn: Option<&Connection>) -> bool {
        if self.owner {
            return true;
        }
        if self.next_try.is_some_and(|t| Instant::now() < t) {
            return false;
        }
        self.next_try = Some(Instant::now() + RETRY_LOCK);
        let _ = std::fs::create_dir_all(&self.dir);
        let path = self.dir.join(format!("{}.lock", self.session_id));
        let file = match OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "archive: cannot open the lock file");
                return false;
            }
        };
        if file.try_lock().is_err() {
            if !std::mem::replace(&mut self.busy_said, true) {
                tracing::debug!(session = %self.session_id, "archive: another follower records this session (said once)");
            }
            return false;
        }
        self.lock = Some(file);
        self.owner = true;
        self.resume(conn);
        true
    }

    /// Re-read what is already archived, so the meta and the index start right: a chunk
    /// of whole lines at a time, never the whole archive in memory (review STO-6).
    fn resume(&mut self, conn: Option<&Connection>) {
        self.adapter = ClaudeAdapter::new();
        self.watchers = Watchers::default();
        self.indexer = Indexer::new(&self.session_id);
        self.indexer.set_archive(&self.archive);
        if let Some(conn) = conn
            && let Err(e) = super::db::remove_session(conn, &self.session_id)
        {
            tracing::warn!(session = %self.session_id, error = %e, "index: clearing the session before re-indexing failed");
        }
        let Ok(file) = File::open(&self.archive) else {
            return;
        };
        let mut reader = std::io::BufReader::new(file);
        let mut chunk = Vec::new();
        loop {
            let n = reader.read_until(b'\n', &mut chunk).unwrap_or(0);
            if n == 0 || chunk.len() >= CHUNK {
                if !chunk.is_empty() {
                    self.note(&chunk, conn);
                    chunk.clear();
                }
                if n == 0 {
                    return;
                }
            }
        }
    }

    fn note(&mut self, bytes: &[u8], conn: Option<&Connection>) {
        let mut events: Vec<Event> = Vec::new();
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            let new = self.adapter.feed(line);
            let cwd = self.adapter.meta().cwd.clone();
            let findings = self.watchers.feed(&new, cwd.as_deref());
            events.extend(new);
            events.extend(findings);
        }
        for e in &events {
            let path = match &e.body {
                EventBody::BackgroundStart(s) => s.output_path.clone(),
                EventBody::BackgroundEvent(b) => b.output_path.clone(),
                _ => None,
            };
            // only task output files: a log line can name any path (review STO-D1)
            self.task_files
                .extend(path.filter(|p| p.extension().is_some_and(|x| x == "output")));
        }
        // with no database the rows would wait forever: the next takeover re-indexes
        // the archive anyway (review STO-10)
        let Some(conn) = conn else {
            return;
        };
        let size = std::fs::metadata(&self.archive).map_or(0, |m| m.len());
        self.indexer.feed(&events, self.adapter.meta(), size);
        if let Err(e) = self.indexer.flush(conn) {
            tracing::warn!(session = %self.session_id, error = %e, "index: writing rows failed");
        }
    }

    fn copy(&mut self, conn: Option<&Connection>) -> std::io::Result<u64> {
        let Ok(src_size) = std::fs::metadata(&self.source).map(|m| m.len()) else {
            return Ok(0); // the log is gone (or not created yet): the archive stays
        };
        let have = std::fs::metadata(&self.archive).map_or(0, |m| m.len());
        if src_size < have {
            self.stopped =
                Some("the log is shorter than the archive (replaced or truncated)".into());
            tracing::warn!(session = %self.session_id, "archive: recording stopped, the log is shorter than the archive");
            return Ok(0);
        }
        if src_size == have {
            return Ok(0);
        }
        let mut src = File::open(&self.source)?;
        if have > 0 && !self.still_a_prefix(&mut src, have)? {
            self.stopped = Some("the log no longer matches the archive".into());
            tracing::warn!(session = %self.session_id, "archive: recording stopped, the log no longer matches the archive");
            return Ok(0);
        }
        src.seek(SeekFrom::Start(have))?;
        let mut data = Vec::new();
        (&mut src).take(CHUNK as u64).read_to_end(&mut data)?;
        let mut end = data.iter().rposition(|b| *b == b'\n');
        // a full chunk with no newline is one long line: read on to its end, bounded;
        // before, every poll read the same window and the archive froze (review STO-7)
        if end.is_none() && data.len() == CHUNK {
            if !self.long_line_seen {
                self.long_line_seen = true;
                tracing::warn!(session = %self.session_id, "archive: a log line longer than 8 MiB; reading on to its end");
            }
            while end.is_none() && data.len() < MAX_LINE {
                let before = data.len();
                (&mut src).take(CHUNK as u64).read_to_end(&mut data)?;
                if data.len() == before {
                    break; // the line is still being written
                }
                end = data[before..]
                    .iter()
                    .position(|b| *b == b'\n')
                    .map(|i| before + i);
            }
            if end.is_none() && data.len() >= MAX_LINE {
                self.stopped = Some("a log line is longer than 256 MiB".into());
                tracing::warn!(session = %self.session_id, "archive: recording stopped, a log line is longer than 256 MiB");
                return Ok(0);
            }
        }
        let Some(end) = end else {
            return Ok(0);
        };
        data.truncate(end + 1);
        std::fs::create_dir_all(&self.dir)?;
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.archive)?
            .write_all(&data)?;
        self.note(&data, conn);
        Ok(data.len() as u64)
    }

    fn still_a_prefix(&self, src: &mut File, have: u64) -> std::io::Result<bool> {
        let check = have.min(CHECK_BYTES);
        let mut a = vec![0; check as usize];
        let mut b = vec![0; check as usize];
        src.seek(SeekFrom::Start(have - check))?;
        src.read_exact(&mut a)?;
        let mut arc = File::open(&self.archive)?;
        arc.seek(SeekFrom::Start(have - check))?;
        arc.read_exact(&mut b)?;
        Ok(a == b)
    }

    fn copy_tool_results(&self) {
        let src = self
            .source
            .with_file_name(&self.session_id)
            .join("tool-results");
        copy_newer(&src, &self.dir.join(&self.session_id).join("tool-results"));
    }

    /// Background tasks write to files Claude Code deletes later: keep a copy (again
    /// while they grow).
    fn copy_task_outputs(&self) {
        let dst = self.dir.join(&self.session_id).join("tasks");
        for f in &self.task_files {
            let Some(name) = f.file_name() else { continue };
            copy_if_grown(f, &dst.join(name));
        }
    }

    fn write_meta(&self) {
        let m = self.adapter.meta();
        let meta = json!({
            "session_id": self.session_id, "project": m.cwd, "title": m.title,
            "claude_code_version": m.claude_version, "started": m.started, "last_update": m.last,
            "turns": m.turns, "original": self.source,
            "archived_bytes": std::fs::metadata(&self.archive).map_or(0, |x| x.len()), "recorded_at": now_secs(),
        });
        let path = self.dir.join(format!("{}.meta.json", self.session_id));
        if let Err(e) = write_atomic(&path, meta.to_string().as_bytes()) {
            tracing::warn!(path = %path.display(), error = %e, "archive: writing the meta file failed");
        }
    }

    /// Release the lock: another process can take over.
    pub fn close(&mut self) {
        if let Some(lock) = self.lock.take() {
            let _ = lock.unlock();
        }
        self.owner = false;
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.close();
    }
}

/// Write through a temporary file next to `path`, so readers never see half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    write_replacing(path, data, false)
}

/// [`write_atomic`], and the data on the disk before the rename: for a file the user
/// cannot lose, Claude Code's settings.json (review SYS-3). Slower: on macOS a full
/// flush takes a large part of a second, too slow for the hook's pointer files.
pub fn write_atomic_synced(path: &Path, data: &[u8]) -> std::io::Result<()> {
    write_replacing(path, data, true)
}

fn write_replacing(path: &Path, data: &[u8], sync: bool) -> std::io::Result<()> {
    // a link is followed: the file it points to is replaced, the link stays (a
    // settings.json kept in a dotfiles folder); the file keeps its mode (review SYS-3)
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mode = std::fs::metadata(&target).ok().map(|m| m.permissions());
    let (tmp, mut file) = temp_next_to(&target, mode.as_ref())?;
    let written = (|| {
        file.write_all(data)?;
        if sync {
            file.sync_all()?;
        }
        std::fs::rename(&tmp, &target)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// A new, empty temporary file next to `target`, with `target`'s mode before anything is
/// written to it: the data (settings.json may hold a secret) is never on the disk under
/// the umask's wider mode (review SYS-29). Created only if nothing is at its name, a link
/// least of all, which would be followed, then renamed over `target` (review SYS-30): on
/// a name in use, the next one.
fn temp_next_to(
    target: &Path,
    mode: Option<&std::fs::Permissions>,
) -> std::io::Result<(PathBuf, File)> {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let pid = std::process::id();
    let mut tries = 0;
    loop {
        let tmp = target.with_file_name(match tries {
            0 => format!(".{name}.{pid}.tmp"),
            n => format!(".{name}.{pid}.{n}.tmp"),
        });
        let mut open = OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        if let Some(mode) = mode {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            open.mode(mode.mode() & 0o7777); // the umask may only narrow it
        }
        match open.open(&tmp) {
            Ok(file) => {
                // the exact mode, the umask's narrowing undone, while the file is empty
                if let Some(mode) = mode
                    && let Err(e) = file.set_permissions(mode.clone())
                {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(e);
                }
                return Ok((tmp, file));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 16 => tries += 1,
            Err(e) => return Err(e),
        }
    }
}

fn copy_if_grown(src: &Path, dst: &Path) {
    let Ok(meta) = std::fs::metadata(src) else {
        return;
    };
    if !meta.is_file() || std::fs::metadata(dst).is_ok_and(|d| d.len() == meta.len()) {
        return;
    }
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::copy(src, dst);
}

fn copy_newer(src: &Path, dst: &Path) {
    let Ok(entries) = std::fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_newer(&path, &target);
        } else {
            copy_if_grown(&path, &target);
        }
    }
}

// ---- retention ------------------------------------------------------------------------

/// One archived session.
#[derive(Debug, Clone, PartialEq)]
pub struct Archived {
    /// The session id.
    pub session_id: String,
    /// Seconds since 1970 of its last update (the meta's, else the log's mtime).
    pub updated: f64,
    /// Bytes: the log plus its folder.
    pub size: u64,
    /// A recorder holds its lock.
    pub held: bool,
}

fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let size = |e: std::fs::DirEntry| {
        let p = e.path();
        if p.is_dir() {
            folder_size(&p)
        } else {
            std::fs::metadata(&p).map_or(0, |m| m.len())
        }
    };
    entries.flatten().map(size).sum()
}

/// Bytes a session takes in the archive: the log plus its folder.
pub fn session_size(dir: &Path, session_id: &str) -> u64 {
    let log = std::fs::metadata(dir.join(format!("{session_id}.jsonl"))).map_or(0, |m| m.len());
    log + folder_size(&dir.join(session_id))
}

fn updated(dir: &Path, session_id: &str) -> f64 {
    let meta = std::fs::read(dir.join(format!("{session_id}.meta.json"))).ok();
    let last = meta
        .and_then(|m| serde_json::from_slice::<serde_json::Value>(&m).ok())
        .and_then(|m| {
            let ts = m.get("last_update")?.as_str()?.to_string();
            crate::adapter::claude::time::parse_ms(&ts)
        });
    last.map_or_else(
        || mtime(&dir.join(format!("{session_id}.jsonl"))),
        |ms| ms as f64 / 1000.0,
    )
}

/// Remove a session's lock file that no recorder holds; true when it was removed. The
/// lock is taken first and the file unlinked while holding it, so a recorder cannot take
/// it between a check and the removal (review STO-14).
pub fn remove_free_lock(dir: &Path, session_id: &str) -> bool {
    let path = dir.join(format!("{session_id}.lock"));
    let Ok(file) = OpenOptions::new().write(true).open(&path) else {
        return false;
    };
    if file.try_lock().is_err() {
        return false; // a recorder holds it
    }
    let removed = std::fs::remove_file(&path).is_ok();
    let _ = file.unlock();
    removed
}

fn held(dir: &Path, session_id: &str) -> bool {
    let path = dir.join(format!("{session_id}.lock"));
    let Ok(file) = OpenOptions::new().write(true).open(&path) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(_) => true,
    }
}

/// Every archived session, oldest first.
pub fn archived(dir: &Path) -> Vec<Archived> {
    let mut out: Vec<Archived> = archived_logs(dir)
        .iter()
        .map(|log| {
            let id = log
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            Archived {
                updated: updated(dir, &id),
                size: session_size(dir, &id),
                held: held(dir, &id),
                session_id: id,
            }
        })
        .collect();
    out.sort_by(|a, b| a.updated.total_cmp(&b.updated));
    out
}

/// Remove archived sessions older than `days`, then the oldest until the archive is
/// under `max_mb`: never one a recorder holds, never one updated in the last 24 hours,
/// never its notes or bookmarks (its board "seen" lists go). Returns what was (or, on a
/// dry run, would be) removed.
pub fn clean_archive(
    dir: &Path,
    conn: Option<&Connection>,
    days: Option<f64>,
    max_mb: Option<f64>,
    dry_run: bool,
    now: f64,
) -> Vec<Archived> {
    let sessions = archived(dir);
    let mut total: u64 = sessions.iter().map(|a| a.size).sum();
    let removable: Vec<&Archived> = sessions
        .iter()
        .filter(|a| !a.held && now - a.updated > KEEP_HOURS * 3600.0)
        .collect();
    let mut gone: Vec<Archived> = match days {
        Some(d) => removable
            .iter()
            .filter(|a| now - a.updated > d * 86_400.0)
            .map(|a| (*a).clone())
            .collect(),
        None => Vec::new(),
    };
    if let Some(mb) = max_mb {
        total -= gone.iter().map(|a| a.size).sum::<u64>();
        for a in &removable {
            if total as f64 <= mb * 1024.0 * 1024.0 {
                break;
            }
            if !gone.contains(a) {
                gone.push((*a).clone());
                total -= a.size;
            }
        }
    }
    gone.sort_by(|a, b| a.updated.total_cmp(&b.updated));
    if !dry_run {
        for a in &gone {
            if let Some(conn) = conn {
                let _ = super::db::remove_session(conn, &a.session_id);
                // the board's cleared entries of that session go with it (review BRD-21)
                let _ = super::settings::drop_acks(conn, &a.session_id);
            }
            for ext in ["jsonl", "meta.json", "lock"] {
                let _ = std::fs::remove_file(dir.join(format!("{}.{ext}", a.session_id)));
            }
            let _ = std::fs::remove_dir_all(dir.join(&a.session_id));
        }
    }
    gone
}

// Unix only: the one test is about Unix file modes (on Windows the module was empty and
// its import unused, which `-D warnings` refuses)
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_temp_file_has_the_targets_mode_before_any_data() {
        // review SYS-29: the data was written under the umask's mode (0644), and the
        // target's 0600 set only after
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ccboard-temp-mode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("settings.json");
        std::fs::write(&target, "{}").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mode = std::fs::metadata(&target).unwrap().permissions();
        let (tmp, file) = temp_next_to(&target, Some(&mode)).unwrap();
        let meta = file.metadata().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(meta.len(), 0, "nothing written yet");
        assert_eq!(meta.permissions().mode() & 0o777, 0o600, "{tmp:?}");
    }
}
