//! Where things are: Claude Code's folder and this app's folder (PLAN section 11).

use std::path::{Path, PathBuf};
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
/// (macOS: `~/Library/Application Support/ccboard`), or the temp folder without a home.
pub fn app_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CCBOARD_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    let dirs = directories::ProjectDirs::from("", "", "ccboard");
    app_dir_or_fallback(dirs.map(|d| d.data_dir().to_path_buf()))
}

/// The platform's data folder for the app, or, without one (no home folder), the
/// system's temp folder: never Claude Code's folder, which ccboard does not write
/// (review FOL-10).
fn app_dir_or_fallback(platform: Option<PathBuf>) -> PathBuf {
    platform.unwrap_or_else(|| std::env::temp_dir().join("ccboard"))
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

/// A path as the core keeps, compares and sends it: parts joined by `/` (PLAN 7.3). On
/// Windows, which takes both separators, `\` becomes `/` and the `\\?\` prefix that
/// `canonicalize` adds goes (`\\?\UNC\host\share` is `//host/share`), so a path from a
/// log, from git and from the file system are the same text. Elsewhere `\` can be part of
/// a name and the text is kept as it is.
pub fn slash(path: &str) -> String {
    if !cfg!(windows) {
        return path.to_string();
    }
    let plain = match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    };
    plain.replace('\\', "/")
}

/// `canonicalize`, without the `\\?\` that Windows puts in front (`\\?\UNC\host\share`
/// is `\\host\share`): Claude Code names a project and its log folder from `C:\...`, and a
/// canonical folder must still match them (PLAN 7.3). Elsewhere the same as
/// `canonicalize`.
pub fn canonical(path: &Path) -> std::io::Result<PathBuf> {
    let real = std::fs::canonicalize(path)?;
    if !cfg!(windows) {
        return Ok(real);
    }
    let text = real.to_string_lossy();
    Ok(match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => PathBuf::from(format!(r"\\{share}")),
        None => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text)),
    })
}

/// The debug log's single file before note 20 (one file per run since, under
/// `debug-logs/`): still gathered by `ccboard debug send` when it is there.
pub const DEBUG_LOG: &str = "debug.log";
/// The flag file that turns the debug log on at the next start without the environment
/// variable (the app's Help → Debug log, 9.13): its presence is the setting. A file, not
/// a database row: the log starts before the database opens, and the command shares it.
pub const DEBUG_FLAG: &str = "debug-log.on";

/// Whether the debug log is wanted: `CCBOARD_DEBUG=1` in the environment, or the flag
/// file in the app folder.
pub fn debug_wanted(app: &Path) -> bool {
    std::env::var_os("CCBOARD_DEBUG").is_some_and(|v| v == "1") || app.join(DEBUG_FLAG).exists()
}

/// This run's debug log file, once [`debug_log`] opened one.
static CURRENT_LOG: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// This run's debug log file, when the log is on (Help → Open debug log).
pub fn current_debug_log() -> Option<&'static Path> {
    CURRENT_LOG.get().map(PathBuf::as_path)
}

/// When the debug log is wanted (`debug_wanted`), send this process's `tracing` messages
/// to its file under `<app>/debug-logs/` (the app and `serve`: one file per run; a short
/// command: `commands.log`; owner's note 20). Otherwise nothing is installed and nothing
/// is written. True when the log is on. Call it once, first thing in a binary, with the
/// build's git commit; call [`crate::diag::close_run`] when it quits cleanly. Old runs go
/// by the retention (Settings → Keep debug logs) at the start.
pub fn debug_log(app: &Path, commit: &str) -> bool {
    if !debug_wanted(app) {
        return false;
    }
    let args: Vec<String> = std::env::args().skip(1).take(2).collect();
    let command = args.join(" ");
    let path = crate::diag::log_path(app, &command, now_secs());
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(app));
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    else {
        return false;
    };
    let subscriber = tracing_subscriber::fmt()
        .with_writer(std::sync::Mutex::new(file))
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .finish();
    if tracing::subscriber::set_global_default(subscriber).is_err() {
        return false;
    }
    let _ = CURRENT_LOG.set(path.clone());
    crate::diag::prune_logs(app, &path);
    tracing::info!(
        version = crate::VERSION,
        commit,
        pid = std::process::id(),
        command,
        "debug log started"
    );
    // the header (owner's note 20): the machine, and the runs that never quit
    let m = crate::diag::machine();
    let get = |k: &str| {
        m.iter()
            .find(|(n, _)| *n == k)
            .map_or("", |(_, v)| v.as_str())
    };
    tracing::info!(
        os = get("os"),
        arch = get("arch"),
        cpu = get("cpu"),
        cores = get("cores"),
        memory_gb = get("memory_gb"),
        "machine"
    );
    for run in crate::diag::open_run(app, commit, &command) {
        tracing::warn!(
            pid = run.pid,
            started = run.started,
            version = run.version,
            commit = run.commit,
            command = run.command,
            "an earlier run ended without quitting (a crash, a kill, or the Mac shut down)"
        );
    }
    crate::diag::log_panics();
    true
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

/// A file's creation and modification times in seconds, from one `stat` (review FOL-17:
/// two per log, every second): creation is the modification time where the system has
/// none; (0, 0) when the file cannot be read.
pub fn times(path: &std::path::Path) -> (f64, f64) {
    match std::fs::metadata(path) {
        Ok(m) => {
            let written = secs(m.modified());
            let born = m.created().map_or(written, |t| secs(Ok(t)));
            (born, written)
        }
        Err(_) => (0.0, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_home_the_app_folder_is_never_in_claude_codes() {
        // review FOL-10: with no platform data folder the app wrote its database, archive
        // and logs under Claude Code's folder ($CLAUDE_CONFIG_DIR/ccboard, or a relative
        // .claude/ccboard)
        let fallback = app_dir_or_fallback(None);
        assert!(
            !fallback.starts_with(claude_dir()),
            "{} is inside Claude Code's folder",
            fallback.display()
        );
        assert!(fallback.is_absolute(), "{}", fallback.display());
        let platform = PathBuf::from("/data/ccboard");
        assert_eq!(app_dir_or_fallback(Some(platform.clone())), platform);
    }

    #[test]
    fn the_flag_file_turns_the_debug_log_on() {
        // 9.13: the app's Help → Debug log writes the flag; the next start reads it
        let dir = std::env::temp_dir().join(format!("ccboard-paths-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let from_env = std::env::var_os("CCBOARD_DEBUG").is_some_and(|v| v == "1");
        assert_eq!(
            super::debug_wanted(&dir),
            from_env,
            "no flag: the environment decides"
        );
        std::fs::write(dir.join(super::DEBUG_FLAG), b"on\n").unwrap();
        assert!(super::debug_wanted(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_files_two_times_come_from_one_read() {
        // review FOL-17: the locator read a log's birth and its mtime with two stats
        let dir = std::env::temp_dir().join(format!("ccboard-times-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s.jsonl");
        std::fs::write(&file, b"{}\n").unwrap();
        let set = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(set)
            .unwrap();
        let (born, written) = times(&file);
        assert_eq!(written, 1_800_000_000.0);
        assert_eq!(written, mtime(&file));
        assert!(born > 0.0, "a birth (or the mtime where there is none)");
        assert_eq!(times(&dir.join("missing")), (0.0, 0.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_is_kept_with_slashes() {
        let cases = [
            (r"C:\Users\dev\demo\a.txt", "C:/Users/dev/demo/a.txt"),
            (r"\\?\C:\Users\dev\demo", "C:/Users/dev/demo"),
            (r"\\?\UNC\host\share\a.txt", "//host/share/a.txt"),
            ("C:/Users/dev/demo/a.txt", "C:/Users/dev/demo/a.txt"),
            ("/Users/dev/demo/a.txt", "/Users/dev/demo/a.txt"),
        ];
        for (path, windows) in cases {
            let want = if cfg!(windows) { windows } else { path };
            assert_eq!(slash(path), want, "{path}");
        }
    }

    #[test]
    fn a_canonical_folder_has_no_verbatim_prefix() {
        let dir = std::env::temp_dir();
        let got = canonical(&dir).unwrap();
        assert!(
            !got.to_string_lossy().starts_with(r"\\?\"),
            "{}",
            got.display()
        );
        assert!(got.is_absolute());
        if !cfg!(windows) {
            assert_eq!(got, std::fs::canonicalize(&dir).unwrap());
        }
    }
}
