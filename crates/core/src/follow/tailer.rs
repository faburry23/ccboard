//! Follow an append-only file from a byte offset, returning complete raw lines.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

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
        }
    }

    /// The file being followed.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The new complete lines since the last poll.
    pub fn poll(&mut self) -> Vec<Vec<u8>> {
        self.reset = false;
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return Vec::new();
        };
        let id = file_id(&meta);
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
            return Vec::new();
        };
        self.more = read_pos + (data.len() as u64) < meta.len();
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

/// What tells a replaced file from the same file: the inode on Unix. Elsewhere there
/// is none, and only a shrinking file is noticed.
#[cfg(unix)]
fn file_id(meta: &std::fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.ino())
}

#[cfg(not(unix))]
fn file_id(_meta: &std::fs::Metadata) -> Option<u64> {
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
