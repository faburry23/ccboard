//! The wake file: the hook touches it on Notification and Stop so the follower reads
//! Claude's live status at once instead of at its next scheduled read.

use std::path::{Path, PathBuf};

use crate::paths::mtime;

/// Notices when the wake file was touched.
#[derive(Debug)]
pub struct Wake {
    path: PathBuf,
    seen: f64,
}

impl Wake {
    /// Watches `<app dir>/wake`.
    pub fn new(app_dir: &Path) -> Self {
        let path = app_dir.join("wake");
        let seen = mtime(&path);
        Self { path, seen }
    }

    /// The wake file's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// True once after each touch.
    pub fn fired(&mut self) -> bool {
        let now = mtime(&self.path);
        if now == self.seen {
            return false;
        }
        self.seen = now;
        true
    }
}
