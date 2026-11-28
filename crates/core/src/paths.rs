//! Where things are: Claude Code's folder and this app's folder (PLAN section 11).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Claude Code's folder: `$CLAUDE_CONFIG_DIR`, or `~/.claude`.
pub fn claude_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    let home = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf());
    home.unwrap_or_default().join(".claude")
}

/// This app's data folder: `$CCBOARD_DIR`, or the platform's data directory
/// (macOS: `~/Library/Application Support/ccboard`).
pub fn app_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CCBOARD_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    let dirs = directories::ProjectDirs::from("", "", "ccboard");
    dirs.map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| claude_dir().join("ccboard"))
}

/// The two folders the core reads and writes, so tests can point them anywhere.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// Claude Code's folder (read only, except `ccboard init`).
    pub claude: PathBuf,
    /// This app's folder.
    pub app: PathBuf,
}

impl Dirs {
    /// The real folders, from the environment.
    pub fn from_env() -> Self {
        Self {
            claude: claude_dir(),
            app: app_dir(),
        }
    }
}

/// Now, in seconds since 1970 (wall clock; used only to order sessions, never for
/// durations).
pub fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// A file time in seconds since 1970, 0 when unknown.
pub fn secs(time: std::io::Result<SystemTime>) -> f64 {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_secs_f64())
}

/// A file's modification time in seconds, 0 when it cannot be read.
pub fn mtime(path: &std::path::Path) -> f64 {
    std::fs::metadata(path).map_or(0.0, |m| secs(m.modified()))
}

/// A file's creation time (its modification time where the system has none).
pub fn birth(path: &std::path::Path) -> f64 {
    match std::fs::metadata(path) {
        Ok(m) => match m.created() {
            Ok(t) => secs(Ok(t)),
            Err(_) => secs(m.modified()),
        },
        Err(_) => 0.0,
    }
}
