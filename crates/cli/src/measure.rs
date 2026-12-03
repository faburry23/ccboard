//! `ccboard measure`: sample CPU and memory of every ccboard process, plus Claude
//! Code, once per interval, then print averages and peaks (PLAN section 15).
//! Read-only: it only looks at processes.

use std::collections::BTreeSet;
use std::io::Write;
use std::time::{Duration, Instant};

use ccboard_core::paths::claude_dir;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(clap::Args)]
pub struct Args {
    /// Process ids to sample.
    pids: Vec<u32>,
    /// Also sample every ccboard process and every running Claude Code session.
    #[arg(long)]
    find: bool,
    /// How long to sample, in seconds (more than 0).
    #[arg(long, default_value_t = 60.0, value_parser = positive)]
    seconds: f64,
    /// Seconds between samples (at least 0.1).
    #[arg(long, default_value_t = 1.0, value_parser = interval)]
    interval: f64,
    /// Also append every sample to this CSV file (seconds, pid, program, cpu %, rss bytes),
    /// for a long run (PLAN 4.5: eight hours, one sample every 30 s).
    #[arg(long, value_name = "FILE")]
    log: Option<std::path::PathBuf>,
}

/// A number of seconds above 0 that a Duration can hold (a negative one or NaN
/// panicked; review SYS-13).
fn positive(text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(s) if s > 0.0 && s.is_finite() && s < 1e9 => Ok(s),
        _ => Err("a number of seconds above 0".into()),
    }
}

/// An interval of at least 0.1 s: 0 refreshed in a tight loop at full CPU (review SYS-13).
fn interval(text: &str) -> Result<f64, String> {
    match positive(text) {
        Ok(s) if s >= 0.1 => Ok(s),
        _ => Err("at least 0.1 seconds".into()),
    }
}

struct Track {
    pid: Pid,
    label: String,
    /// The CSV's program column.
    program: String,
    cpu: Vec<f32>,
    rss: Vec<u64>,
}

pub fn run(args: &Args) -> anyhow::Result<()> {
    let refresh = ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_cmd(UpdateKind::OnlyIfNotSet);
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);
    let mut pids: BTreeSet<Pid> = args.pids.iter().map(|p| Pid::from_u32(*p)).collect();
    if args.find {
        pids.extend(find(&system));
    }
    if pids.is_empty() {
        anyhow::bail!("no processes (give pids or --find)");
    }
    // Claude Code's processes by its own session files: an npm install runs as `node`
    let claude: BTreeSet<Pid> = if args.find {
        claude_pids().into_iter().collect()
    } else {
        BTreeSet::new()
    };
    let mut tracks: Vec<Track> = pids
        .iter()
        .map(|pid| {
            let mut t = track(&system, *pid);
            t.program = program_column(&t.label, claude.contains(pid));
            t
        })
        .collect();
    let started = Instant::now();
    let end = started + Duration::from_secs_f64(args.seconds);
    let watched: Vec<Pid> = pids.iter().copied().collect();
    let mut log = match &args.log {
        Some(path) => {
            let new = !path.exists();
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(path)?;
            if new {
                writeln!(f, "seconds,pid,program,cpu_percent,rss_bytes")?;
            }
            Some(f)
        }
        None => None,
    };
    while Instant::now() < end {
        std::thread::sleep(Duration::from_secs_f64(args.interval)); // the sampling interval
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&watched), true, refresh);
        let at = started.elapsed().as_secs_f64();
        for t in &mut tracks {
            if let Some(p) = system.process(t.pid) {
                t.cpu.push(p.cpu_usage());
                t.rss.push(p.memory());
                if let Some(f) = log.as_mut() {
                    let program = &t.program;
                    writeln!(
                        f,
                        "{at:.0},{},{program},{:.1},{}",
                        t.pid,
                        p.cpu_usage(),
                        p.memory()
                    )?;
                }
            }
        }
    }
    print_table(&tracks, args);
    Ok(())
}

/// Every ccboard program (by its program name) and every live Claude Code session.
fn find(system: &System) -> Vec<Pid> {
    let me = Pid::from_u32(std::process::id());
    let mut out: Vec<Pid> = system
        .processes()
        .iter()
        .filter(|(pid, p)| **pid != me && program(p).contains("ccboard"))
        .map(|(pid, _)| *pid)
        .collect();
    out.extend(
        claude_pids()
            .into_iter()
            .filter(|pid| system.process(*pid).is_some()),
    );
    out
}

fn program(p: &sysinfo::Process) -> String {
    let first = p.cmd().first().map(|c| c.to_string_lossy().into_owned());
    let first = first.unwrap_or_else(|| p.name().to_string_lossy().into_owned());
    std::path::Path::new(&first)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or(first)
}

fn claude_pids() -> Vec<Pid> {
    let Ok(entries) = std::fs::read_dir(claude_dir().join("sessions")) else {
        return Vec::new();
    };
    let pid_of = |path: std::path::PathBuf| {
        let d: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        d.get("pid")?.as_u64().map(|p| Pid::from_u32(p as u32))
    };
    entries.flatten().filter_map(|e| pid_of(e.path())).collect()
}

fn track(system: &System, pid: Pid) -> Track {
    let label = match system.process(pid) {
        Some(p) => {
            let cmd: Vec<String> = p
                .cmd()
                .iter()
                .take(3)
                .map(|c| c.to_string_lossy().into_owned())
                .collect();
            let mut label = cmd.join(" ");
            if let Some(first) = cmd.first() {
                label = label.replacen(first.as_str(), &program(p), 1);
            }
            label
        }
        None => format!("pid {pid}"),
    };
    Track {
        pid,
        program: program_column(&label, false),
        label,
        cpu: Vec::new(),
        rss: Vec::new(),
    }
}

/// The CSV's program column for a row: `claude` for a Claude Code session's process
/// (found through its session file), else its program's file name (review SYS-15).
fn program_column(label: &str, claude: bool) -> String {
    if claude {
        return "claude".into();
    }
    label.split(' ').next().unwrap_or("").to_string()
}

fn avg_f(v: &[f32]) -> f64 {
    v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len() as f64
}

fn avg_u(v: &[u64]) -> f64 {
    v.iter().sum::<u64>() as f64 / v.len() as f64
}

fn print_table(tracks: &[Track], args: &Args) {
    let rows: Vec<&Track> = tracks.iter().filter(|t| !t.cpu.is_empty()).collect();
    // first and last RSS and the growth between them: PLAN 4.5 asks for under 20 % over
    // eight hours
    println!(
        "{:<34} {:>7} {:>9} {:>9} {:>11} {:>11} {:>9} {:>9} {:>7}",
        "process",
        "pid",
        "avg CPU%",
        "max CPU%",
        "avg RSS MB",
        "max RSS MB",
        "first MB",
        "last MB",
        "growth"
    );
    for t in &rows {
        let max_cpu = t.cpu.iter().copied().fold(0.0f32, f32::max);
        let max_rss = t.rss.iter().copied().max().unwrap_or(0);
        let (first, last) = (t.rss[0] as f64, t.rss[t.rss.len() - 1] as f64);
        let growth = if first > 0.0 {
            format!("{:+.0}%", (last - first) / first * 100.0)
        } else {
            String::new()
        };
        println!(
            "{:<34} {:>7} {:>9.1} {:>9.1} {:>11.1} {:>11.1} {:>9.1} {:>9.1} {:>7}",
            t.label.chars().take(34).collect::<String>(),
            t.pid,
            avg_f(&t.cpu),
            max_cpu,
            avg_u(&t.rss) / 1e6,
            max_rss as f64 / 1e6,
            first / 1e6,
            last / 1e6,
            growth
        );
    }
    let ours: Vec<&&Track> = rows
        .iter()
        .filter(|t| t.label.starts_with("ccboard"))
        .collect();
    for (name, group) in [
        ("total ccboard", ours),
        ("total all", rows.iter().collect()),
    ] {
        if group.is_empty() {
            continue;
        }
        let cpu: f64 = group.iter().map(|t| avg_f(&t.cpu)).sum();
        let rss: f64 = group.iter().map(|t| avg_u(&t.rss)).sum();
        println!(
            "{name:<34} {:>7} {cpu:>9.1} {:>9} {:>11.1}",
            group.len(),
            "",
            rss / 1e6
        );
    }
    println!(
        "\n{} processes, {:.0} s, one sample every {} s",
        rows.len(),
        args.seconds,
        args.interval
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claude_code_process_is_named_claude_whatever_runs_it() {
        // review SYS-15: Claude Code installed with npm runs as `node`; 9.13's CSV is
        // read for its `claude` rows
        assert_eq!(program_column("node /opt/claude/cli.js", true), "claude");
        assert_eq!(program_column("ccboard-app", false), "ccboard-app");
        assert_eq!(program_column("node server.js", false), "node");
    }
}
