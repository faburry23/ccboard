//! What the debug log says about the run itself (owner's note 20): a header at start (the
//! build, the machine), a crash's panic and backtrace, and whether the previous run quit
//! cleanly. Never a session's content.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::follow::status::pid_alive;
use crate::paths::now_secs;

/// The folder of run marks: one file per process with the debug log on, removed when it
/// quits cleanly. Per process, so the app and `ccboard serve` never take each other's.
pub const RUNS: &str = "debug-runs";

/// A run whose process is gone without having quit: what it was.
#[derive(Debug, Clone, PartialEq)]
pub struct Unfinished {
    /// Its process id.
    pub pid: u32,
    /// When it started, in s since 1970.
    pub started: f64,
    /// Its version and build commit.
    pub version: String,
    /// The build's git commit.
    pub commit: String,
    /// The command (`serve`, the app's empty one).
    pub command: String,
}

fn mark(app: &Path, pid: u32) -> PathBuf {
    app.join(RUNS).join(format!("{pid}.json"))
}

/// Whether a run is long enough to mark: the app (no command) and `serve`. A short command
/// (`status`, `sessions | head` cut by its pipe) ending early is no crash worth naming.
pub fn marks(command: &str) -> bool {
    command.is_empty() || command.split_whitespace().next() == Some("serve")
}

/// Mark this run as open (when [`marks`] says so), and return the earlier runs whose
/// process is gone though they never quit (a crash, a kill, the Mac shut down): their
/// marks are taken away.
pub fn open_run(app: &Path, commit: &str, command: &str) -> Vec<Unfinished> {
    let me = std::process::id();
    let dir = app.join(RUNS);
    let _ = std::fs::create_dir_all(&dir);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            let _ = std::fs::remove_file(&path);
            continue;
        };
        let pid = v["pid"].as_u64().and_then(|p| u32::try_from(p).ok());
        let Some(pid) = pid.filter(|p| *p != me && !pid_alive(*p)) else {
            continue;
        };
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        out.push(Unfinished {
            pid,
            started: v["started"].as_f64().unwrap_or(0.0),
            version: text("version"),
            commit: text("commit"),
            command: text("command"),
        });
        let _ = std::fs::remove_file(&path);
    }
    if marks(command) {
        let this = json!({"pid": me, "started": now_secs(), "version": crate::VERSION,
                          "commit": commit, "command": command});
        let _ = std::fs::write(mark(app, me), this.to_string());
    }
    out
}

/// The debug log's folder: one file per run of the app or `serve`, and `commands.log`
/// shared by the short commands (owner's note 20).
pub const LOGS: &str = "debug-logs";
/// The short commands' file, cut back to its last [`COMMANDS_MAX`] bytes.
pub const COMMANDS_LOG: &str = "commands.log";
/// How much of `commands.log` is kept.
pub const COMMANDS_MAX: u64 = 1_000_000;
/// The retention's settings and defaults (Settings → Keep debug logs; owner, 2026-12-09):
/// runs older than this many days, then the oldest beyond this many MB, go at a start.
pub const KEEP_DAYS: &str = "debug.keep_days";
/// The size cap's setting.
pub const KEEP_MB: &str = "debug.keep_mb";
/// The defaults: a week, 50 MB (an active day writes well under 1 MB).
pub const KEEP_DAYS_DEFAULT: f64 = 7.0;
/// The size cap's default.
pub const KEEP_MB_DEFAULT: f64 = 50.0;

/// The file this run writes: its own for the app and `serve`, named by its start (so
/// names sort by time), else `commands.log`.
pub fn log_path(app: &Path, command: &str, now: f64) -> PathBuf {
    let dir = app.join(LOGS);
    if !marks(command) {
        return dir.join(COMMANDS_LOG);
    }
    let stamp: String = crate::store::search::iso(now)
        .chars()
        .take(19)
        .map(|c| if c == ':' { '-' } else { c })
        .collect();
    dir.join(format!("{stamp}-{}.log", std::process::id()))
}

/// A run's file, as the retention sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct LogFile {
    /// Its name in the folder.
    pub name: String,
    /// Its modification time, in s since 1970.
    pub mtime: f64,
    /// Its size.
    pub bytes: u64,
}

/// Which run files to delete: those older than `days`, then the oldest until the folder
/// is within `max_bytes`; never `current` nor `commands.log`. Pure, so its tests set
/// every time.
pub fn prune(files: &[LogFile], now: f64, days: f64, max_bytes: u64, current: &str) -> Vec<String> {
    let mut runs: Vec<&LogFile> = files.iter().filter(|f| f.name != COMMANDS_LOG).collect();
    runs.sort_by(|a, b| a.mtime.total_cmp(&b.mtime));
    let mut out = Vec::new();
    let mut total: u64 = runs.iter().map(|f| f.bytes).sum();
    for f in &runs {
        if f.name == current {
            continue;
        }
        if now - f.mtime > days * 86_400.0 || total > max_bytes {
            out.push(f.name.clone());
            total = total.saturating_sub(f.bytes);
        }
    }
    out
}

/// The retention's limits, from the settings (best effort: the defaults otherwise).
pub fn retention(app: &Path) -> (f64, f64) {
    let values = crate::store::db::open(&crate::store::db_path(app))
        .ok()
        .and_then(|c| crate::store::settings::get_all(&c).ok())
        .unwrap_or_default();
    let get = |k: &str, d: f64| {
        values
            .get(k)
            .and_then(Value::as_f64)
            .filter(|v| *v > 0.0)
            .unwrap_or(d)
    };
    (
        get(KEEP_DAYS, KEEP_DAYS_DEFAULT),
        get(KEEP_MB, KEEP_MB_DEFAULT),
    )
}

/// Apply the retention to the folder, the current run kept; `commands.log` cut back.
pub fn prune_logs(app: &Path, current: &Path) {
    let dir = app.join(LOGS);
    let (days, mb) = retention(app);
    let files: Vec<LogFile> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            meta.is_file().then(|| LogFile {
                name: e.file_name().to_string_lossy().into_owned(),
                mtime: crate::paths::secs(meta.modified()),
                bytes: meta.len(),
            })
        })
        .collect();
    let current = current
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    for name in prune(&files, now_secs(), days, (mb * 1e6) as u64, &current) {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let commands = dir.join(COMMANDS_LOG);
    if std::fs::metadata(&commands).is_ok_and(|m| m.len() > COMMANDS_MAX)
        && let Ok(text) = std::fs::read(&commands)
    {
        let keep = &text[text.len() - COMMANDS_MAX as usize..];
        let _ = std::fs::write(&commands, keep);
    }
}

/// This run quits cleanly: its mark goes. A run that never gets here is reported by the
/// next start as "ended without quitting".
pub fn close_run(app: &Path) {
    let _ = std::fs::remove_file(mark(app, std::process::id()));
}

/// The machine, for the debug log's header: the system, the processor, the memory.
pub fn machine() -> Vec<(&'static str, String)> {
    use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
    let system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    let cpu = system
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_default();
    vec![
        ("os", System::long_os_version().unwrap_or_default()),
        ("arch", std::env::consts::ARCH.to_string()),
        ("cpu", cpu),
        ("cores", system.cpus().len().to_string()),
        (
            "memory_gb",
            format!("{:.1}", system.total_memory() as f64 / 1e9),
        ),
    ]
}

/// A panic goes to the debug log with its backtrace before the process dies (the run's
/// mark stays, so the next start says it ended without quitting); then the usual hook runs.
pub fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(panic = %info, backtrace = %backtrace, "panicked");
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ccboard-diag-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_run_that_never_quit_is_reported_once_and_a_clean_one_never() {
        let app = dir("runs");
        // a crashed run: its process is gone, its mark stayed
        std::fs::create_dir_all(app.join(RUNS)).unwrap();
        let gone = json!({"pid": 999_999_997u32, "started": 1000.0, "version": "0.1.0",
                          "commit": "abc1234", "command": "serve"});
        std::fs::write(app.join(RUNS).join("999999997.json"), gone.to_string()).unwrap();
        let found = open_run(&app, "def5678", "");
        assert_eq!(
            found,
            [Unfinished {
                pid: 999_999_997,
                started: 1000.0,
                version: "0.1.0".into(),
                commit: "abc1234".into(),
                command: "serve".into(),
            }]
        );
        // reported once: its mark is gone; this run's is there
        assert!(!app.join(RUNS).join("999999997.json").exists());
        assert!(mark(&app, std::process::id()).exists());
        assert!(
            open_run(&app, "def5678", "").is_empty(),
            "this process runs"
        );
        // a clean quit leaves nothing to report
        close_run(&app);
        assert!(!mark(&app, std::process::id()).exists());
        std::fs::remove_dir_all(&app).unwrap();
    }

    #[test]
    fn the_retention_keeps_a_week_then_a_size_never_the_current_run() {
        let day = 86_400.0;
        let now = 100.0 * day;
        let f = |name: &str, age_days: f64, mb: u64| LogFile {
            name: name.into(),
            mtime: now - age_days * day,
            bytes: mb * 1_000_000,
        };
        let files = [
            f("a.log", 9.0, 1),  // older than a week
            f("b.log", 3.0, 30), // the oldest within the week
            f("c.log", 2.0, 15),
            f("d.log", 1.0, 10),
            f("now.log", 8.0, 99), // the current run: never, though old and big
            f(COMMANDS_LOG, 30.0, 1),
        ];
        // a week: a goes; then 30 + 15 + 10 + 99 is over 50 MB: b, c, d go, oldest first
        assert_eq!(
            prune(&files, now, 7.0, 50_000_000, "now.log"),
            ["a.log", "b.log", "c.log", "d.log"]
        );
        // a roomier cap: only the week's limit bites
        assert_eq!(prune(&files, now, 7.0, 500_000_000, "now.log"), ["a.log"]);
        // the commands' file is never a run
        assert!(!prune(&files, now, 0.5, 0, "now.log").contains(&COMMANDS_LOG.to_string()));
    }

    #[test]
    fn a_run_has_its_own_file_and_a_short_command_shares_one() {
        let app = Path::new("/x");
        let run = log_path(app, "", 0.0);
        assert!(run.starts_with("/x/debug-logs"));
        let name = run.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("1970-01-01T00-00-00-") && name.ends_with(".log"),
            "{name}"
        );
        assert_eq!(
            log_path(app, "status", 0.0),
            Path::new("/x/debug-logs/commands.log")
        );
    }

    #[test]
    fn only_the_app_and_serve_leave_a_mark() {
        assert!(marks("") && marks("serve") && marks("serve --port 0"));
        assert!(!marks("status") && !marks("sessions"));
        let app = dir("short");
        assert!(open_run(&app, "x", "status").is_empty());
        assert!(!mark(&app, std::process::id()).exists());
        std::fs::remove_dir_all(&app).unwrap();
    }

    #[test]
    fn the_machine_is_described_without_anything_of_the_user() {
        let m = machine();
        let names: Vec<&str> = m.iter().map(|(k, _)| *k).collect();
        assert_eq!(names, ["os", "arch", "cpu", "cores", "memory_gb"]);
        assert!(
            m.iter()
                .find(|(k, _)| *k == "cores")
                .unwrap()
                .1
                .parse::<usize>()
                .unwrap()
                > 0
        );
        let home = std::env::var("HOME").unwrap_or_default();
        assert!(home.is_empty() || m.iter().all(|(_, v)| !v.contains(&home)));
    }
}
