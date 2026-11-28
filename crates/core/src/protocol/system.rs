//! System samples for the system pane: CPU per core, memory, swap, load, and Claude
//! Code's own CPU and memory. Taken once per second, only while a client asked.

use std::path::Path;

use serde_json::{Value, json};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// The live Claude Code processes, from their status files.
fn claude_pids(claude_dir: &Path) -> Vec<Pid> {
    let Ok(entries) = std::fs::read_dir(claude_dir.join("sessions")) else {
        return Vec::new();
    };
    let pid = |path: std::path::PathBuf| {
        let d: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        d.get("pid")?.as_u64().map(|p| Pid::from_u32(p as u32))
    };
    entries.flatten().filter_map(|e| pid(e.path())).collect()
}

/// One sample.
pub fn sample(system: &mut System, claude_dir: &Path) -> Value {
    system.refresh_cpu_usage();
    system.refresh_memory();
    let pids = claude_pids(claude_dir);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let claude = pids
        .iter()
        .filter_map(|p| system.process(*p))
        .fold((0.0f32, 0u64), |(cpu, rss), p| {
            (cpu + p.cpu_usage(), rss + p.memory())
        });
    let load = System::load_average();
    json!({
        "cpu_per_core": system.cpus().iter().map(|c| c.cpu_usage()).collect::<Vec<_>>(),
        "mem": {"used": system.used_memory(), "total": system.total_memory()},
        "swap": {"used": system.used_swap(), "total": system.total_swap()},
        "load": [load.one, load.five, load.fifteen],
        "claude": {"cpu": claude.0, "rss": claude.1},
    })
}
