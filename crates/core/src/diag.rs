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
