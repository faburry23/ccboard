//! Follow an append-only file from a byte offset, returning complete raw lines.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The most bytes one `poll` reads, so a huge log is replayed in steps.
pub const CHUNK: usize = 4 * 1024 * 1024;

/// Reads new complete lines from a file as it grows.
///
/// `poll()` returns complete lines as raw bytes, trailing newline included, so the
/// caller can mirror them byte for byte. A trailing partial line waits for its
/// newline. `offset` is always just after the last complete line returned.
#[derive(Debug)]
pub struct Tailer {
    path: PathBuf,
    /// Just after the last complete line returned.
    pub offset: u64,
    /// Set by the last `poll` when the file was truncated or replaced.
    pub reset: bool,
    /// Set by the last `poll` when it stopped at the chunk size with data left.
    pub more: bool,
    chunk: usize,
    buf: Vec<u8>,
    file_id: Option<u64>,
    pace: Option<Pace>,
}

/// An archived log played back at its own pace times `speed` (PLAN 3.6, replay).
///
/// Only where each line is and when it happened is kept; a line is read from the file
/// when it is due (review.md B.6: a 220 MB archive is not held in memory).
#[derive(Debug)]
struct Pace {
    /// Lines not yet given out.
    lines: VecDeque<PacedLine>,
    /// The archive, kept open while lines remain.
    file: Option<File>,
    started: Instant,
    speed: f64,
    /// Since when it is paused (the replay's space key).
    paused_at: Option<Instant>,
}

/// One line of a paced replay: its time (ms since the first line's), where it starts in
/// the file and its length (newline included).
#[derive(Debug, Clone, Copy)]
struct PacedLine {
    ms: i64,
    at: u64,
    len: u32,
}

/// The log time of a raw line (its `timestamp`), when it has one. A cheap scan for the
/// key rather than a JSON parse: the adapter parses the line once, later. The first
/// `"timestamp"` key is the line's own in Claude Code's logs; inside a JSON string the
/// quotes would be escaped, so text never matches.
fn line_ms(line: &[u8]) -> Option<i64> {
    const KEY: &[u8] = b"\"timestamp\"";
    let at = line.windows(KEY.len()).position(|w| w == KEY)? + KEY.len();
    let rest = &line[at..];
    let rest = &rest[rest.iter().position(|b| !b.is_ascii_whitespace())?..];
    let rest = rest.strip_prefix(b":")?;
    let rest = &rest[rest.iter().position(|b| !b.is_ascii_whitespace())?..];
    let rest = rest.strip_prefix(b"\"")?;
    let end = rest.iter().position(|b| *b == b'"')?;
    crate::adapter::claude::time::parse_ms(std::str::from_utf8(&rest[..end]).ok()?)
}

/// Where each complete line of `path` is and when it happened.
fn index_lines(path: &Path) -> (Option<File>, VecDeque<PacedLine>) {
    use std::io::BufRead;
    let Ok(file) = File::open(path) else {
        return (None, VecDeque::new());
    };
    let mut reader = std::io::BufReader::with_capacity(1 << 20, &file);
    let mut lines = VecDeque::new();
    let (mut first, mut last, mut at) = (None::<i64>, 0, 0u64);
    let mut line = Vec::new();
    loop {
        line.clear();
        let Ok(n) = reader.read_until(b'\n', &mut line) else {
            break;
        };
        if n == 0 || !line.ends_with(b"\n") {
            break;
        }
        if let Some(ms) = line_ms(&line) {
            let start = *first.get_or_insert(ms);
            last = last.max(ms - start);
        }
        let len = u32::try_from(n).unwrap_or(u32::MAX);
        lines.push_back(PacedLine { ms: last, at, len });
        at += n as u64;
    }
    drop(reader);
    (Some(file), lines)
}

impl Tailer {
    /// A tailer that starts at `offset`.
    pub fn new(path: &Path, offset: u64) -> Self {
        Self::with_chunk(path, offset, CHUNK)
    }

    /// A tailer that reads at most `chunk` bytes per poll.
    pub fn with_chunk(path: &Path, offset: u64, chunk: usize) -> Self {
        Self {
            path: path.to_path_buf(),
            offset,
            reset: false,
            more: false,
            chunk: chunk.max(1),
            buf: Vec::new(),
            file_id: None,
            pace: None,
        }
    }

    /// A tailer that gives out a finished log's lines as they happened, `speed` times
    /// faster (0 = all at once). A line without a time goes out with the one before.
    pub fn paced(path: &Path, speed: f64) -> Self {
        let mut t = Self::new(path, 0);
        let (file, lines) = index_lines(path);
        t.pace = Some(Pace {
            lines,
            file,
            started: Instant::now(),
            speed,
            paused_at: None,
        });
        t
    }

    /// Pause or resume a paced replay; the time spent paused does not count. No effect on
    /// a live tailer.
    pub fn set_paused(&mut self, paused: bool) {
        let Some(pace) = self.pace.as_mut() else {
            return;
        };
        match (paused, pace.paused_at) {
            (true, None) => pace.paused_at = Some(Instant::now()),
            (false, Some(at)) => {
                pace.started += at.elapsed();
                pace.paused_at = None;
            }
            _ => {}
        }
    }

    /// For a paced replay: the bytes it keeps per line not yet given out (review.md B.6).
    pub fn paced_resident_bytes(&self) -> Option<usize> {
        self.pace
            .as_ref()
            .map(|p| p.lines.len() * std::mem::size_of::<PacedLine>())
    }

    /// For a paced replay: (paused, every line given out). None for a live tailer.
    pub fn replay_state(&self) -> Option<(bool, bool)> {
        self.pace
            .as_ref()
            .map(|p| (p.paused_at.is_some(), p.lines.is_empty()))
    }

    /// The file being followed.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The new complete lines since the last poll.
    pub fn poll(&mut self) -> Vec<Vec<u8>> {
        if let Some(pace) = self.pace.as_mut() {
            let (lines, more) = pace.due(&mut self.offset, self.chunk);
            self.more = more;
            return lines;
        }
        self.reset = false;
        let Ok(meta) = std::fs::metadata(&self.path) else {
            // gone or unreadable: nothing more until it is back (a caller that reads while
            // `more` is set would never stop otherwise)
            self.more = false;
            return Vec::new();
        };
        let id = file_id(&self.path, &meta);
        if self.file_id.is_some() && id != self.file_id {
            self.restart();
        }
        self.file_id = id;
        if meta.len() < self.read_pos() {
            self.restart();
        }
        let read_pos = self.read_pos();
        if meta.len() == read_pos {
            self.more = false;
            return Vec::new();
        }
        let Ok(data) = self.read_at(read_pos) else {
            self.more = false;
            return Vec::new();
        };
        self.more = more_after(read_pos, data.len(), meta.len());
        self.buf.extend_from_slice(&data);
        self.take_lines()
    }

    fn read_pos(&self) -> u64 {
        self.offset + self.buf.len() as u64
    }

    fn read_at(&self, pos: u64) -> std::io::Result<Vec<u8>> {
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(pos))?;
        let mut data = Vec::new();
        file.take(self.chunk as u64).read_to_end(&mut data)?;
        Ok(data)
    }

    fn take_lines(&mut self) -> Vec<Vec<u8>> {
        let Some(last_newline) = self.buf.iter().rposition(|b| *b == b'\n') else {
            return Vec::new();
        };
        let rest = self.buf.split_off(last_newline + 1);
        let complete = std::mem::replace(&mut self.buf, rest);
        self.offset += complete.len() as u64;
        complete
            .split_inclusive(|b| *b == b'\n')
            .map(<[u8]>::to_vec)
            .collect()
    }

    fn restart(&mut self) {
        self.offset = 0;
        self.buf.clear();
        self.reset = true;
    }
}

impl Pace {
    /// The lines whose time has come, at most about `chunk` bytes of them; and whether
    /// more are due already.
    fn due(&mut self, offset: &mut u64, chunk: usize) -> (Vec<Vec<u8>>, bool) {
        if self.paused_at.is_some() {
            return (Vec::new(), false);
        }
        let now = self.started.elapsed().as_secs_f64() * 1000.0 * self.speed;
        let speed = self.speed;
        let is_due = move |l: &PacedLine| speed <= 0.0 || (l.ms as f64) <= now;
        let mut out = Vec::new();
        let mut read = 0usize;
        while let Some(line) = self.lines.front().copied() {
            if !is_due(&line) || (read > 0 && read + line.len as usize > chunk) {
                break;
            }
            self.lines.pop_front();
            *offset += u64::from(line.len);
            read += line.len as usize;
            if let Some(bytes) = self.read(line) {
                out.push(bytes);
            }
        }
        if self.lines.is_empty() {
            self.file = None;
        }
        let more = self.lines.front().is_some_and(is_due);
        (out, more)
    }

    /// One line's bytes from the archive.
    fn read(&mut self, line: PacedLine) -> Option<Vec<u8>> {
        let file = self.file.as_mut()?;
        let mut bytes = vec![0; line.len as usize];
        file.seek(SeekFrom::Start(line.at)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }
}

/// What tells a replaced file from the same file: the inode on Unix, the file index on
/// Windows (its creation time does not: NTFS gives a file made under a just-removed name
/// the old one's for 15 s). Elsewhere there is none, and only a shrinking file is noticed.
#[cfg(unix)]
fn file_id(_path: &Path, meta: &std::fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.ino())
}

/// Opened only to ask: `File::open` on Windows shares reading, writing and deleting, so
/// Claude Code's writes and renames go on.
#[cfg(windows)]
fn file_id(path: &Path, _meta: &std::fs::Metadata) -> Option<u64> {
    let file = File::open(path).ok()?;
    winapi_util::file::information(&file)
        .ok()
        .map(|i| i.file_index())
}

#[cfg(not(any(unix, windows)))]
fn file_id(_path: &Path, _meta: &std::fs::Metadata) -> Option<u64> {
    None
}

/// The offset just after the last complete line (to start at the end, `history: tail`).
pub fn end_offset(path: &Path) -> u64 {
    let Ok(mut file) = File::open(path) else {
        return 0;
    };
    let Ok(size) = file.seek(SeekFrom::End(0)) else {
        return 0;
    };
    let back = size.min(1 << 20);
    let mut tail = Vec::new();
    if file.seek(SeekFrom::Start(size - back)).is_err() || file.read_to_end(&mut tail).is_err() {
        return 0;
    }
    match tail.iter().rposition(|b| *b == b'\n') {
        Some(i) => size - back + i as u64 + 1,
        None => size - back,
    }
}

/// Whether a read of `got` bytes at `read_pos` left more of a file of `len` bytes. A
/// read of nothing never does, whatever the size says (review FOL-6).
fn more_after(read_pos: u64, got: usize, len: u64) -> bool {
    got > 0 && read_pos + (got as u64) < len
}

#[cfg(test)]
mod more_tests {
    use super::more_after;

    #[test]
    fn a_read_of_nothing_is_never_more() {
        // review FOL-6: a file system whose size runs ahead of its data (a network or FUSE
        // mount) returns 0 bytes while the size says more; `more` kept read_lines looping
        // with nothing read, under the hub lock
        assert!(!more_after(100, 0, 500), "0 bytes read, more set");
        assert!(more_after(100, 50, 500));
        assert!(!more_after(100, 400, 500));
    }
}
