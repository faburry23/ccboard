//! `ccboard ps`: the ccboard processes on this machine, and stopping them.

use std::time::Duration;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System, UpdateKind};

#[derive(clap::Args)]
pub struct Args {
    /// Stop these processes (or, with no pid, every one listed).
    #[arg(long)]
    kill: bool,
    /// Process ids to stop with --kill.
    pids: Vec<u32>,
}

/// One ccboard process.
pub struct Proc {
    pub pid: u32,
    pub what: String,
    pub args: String,
    pub folder: String,
    pub started: u64,
    pub rss: u64,
}

/// (what, rest) for a ccboard command line, None for anything else.
pub fn what(cmd: &[String]) -> Option<(String, String)> {
    let first = cmd.first()?;
    let name = std::path::Path::new(first).file_name()?.to_string_lossy();
    match name.as_ref() {
        "ccboard-app" => Some(("app".into(), cmd[1..].join(" "))),
        "ccboard" => {
            let rest = &cmd[1..];
            match rest.first() {
                Some(sub) if !sub.starts_with('-') => Some((sub.clone(), rest[1..].join(" "))),
                _ => Some(("ccboard".into(), rest.join(" "))),
            }
        }
        _ => None,
    }
}

pub fn find(system: &System) -> Vec<Proc> {
    let me = Pid::from_u32(std::process::id());
    let mut out: Vec<Proc> = Vec::new();
    for (pid, p) in system.processes() {
        let cmd: Vec<String> = p
            .cmd()
            .iter()
            .map(|c| c.to_string_lossy().into_owned())
            .collect();
        let Some((what, args)) = (*pid != me).then(|| self::what(&cmd)).flatten() else {
            continue;
        };
        let folder = p
            .cwd()
            .map_or("?".into(), |c| c.to_string_lossy().into_owned());
        out.push(Proc {
            pid: pid.as_u32(),
            what,
            args,
            folder,
            started: p.start_time(),
            rss: p.memory(),
        });
    }
    out.sort_by_key(|p| p.started);
    out
}

fn age(started: u64, now: u64) -> String {
    let s = now.saturating_sub(started);
    match s {
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h{:02}m", s / 3600, s % 3600 / 60),
        s => format!("{}d{}h", s / 86_400, s % 86_400 / 3600),
    }
}

pub fn run(args: &Args) -> anyhow::Result<u8> {
    let mut system = System::new();
    let refresh = ProcessRefreshKind::nothing()
        .with_memory()
        .with_cmd(UpdateKind::Always)
        .with_cwd(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);
    let procs = find(&system);
    if args.kill {
        // only ccboard's own processes, never one a pid names by mistake (Claude Code's
        // among them: ccboard never controls Claude; review SYS-7)
        let ours: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        let pids: Vec<u32> = if args.pids.is_empty() {
            ours
        } else {
            let (mine, not): (Vec<u32>, Vec<u32>) =
                args.pids.iter().partition(|p| ours.contains(p));
            for pid in not {
                println!("{pid}: not a ccboard process, left alone");
            }
            mine
        };
        let total = pids.len();
        if total == 0 {
            println!("stopped 0 of 0 process(es)");
            return Ok(0);
        }
        for pid in &pids {
            if let Some(p) = system.process(Pid::from_u32(*pid)) {
                let _ = p.kill_with(Signal::Term);
            }
        }
        std::thread::sleep(Duration::from_secs(1)); // give them a moment to exit cleanly
        system.refresh_processes(ProcessesToUpdate::All, true);
        let left: Vec<u32> = pids
            .into_iter()
            .filter(|p| system.process(Pid::from_u32(*p)).is_some())
            .collect();
        for pid in &left {
            if let Some(p) = system.process(Pid::from_u32(*pid)) {
                p.kill();
            }
        }
        println!("stopped {} of {total} process(es)", total - left.len());
        return Ok(0);
    }
    if procs.is_empty() {
        println!("no ccboard processes");
        return Ok(1);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let home = std::env::var("HOME").unwrap_or_default();
    println!(
        "{:<8} {:<8} {:>6}  {:<10} {:<30} ARGS",
        "PID", "RUNNING", "MEM", "WHAT", "FOLDER"
    );
    for p in procs {
        let folder = if !home.is_empty() && p.folder.starts_with(&home) {
            format!("~{}", &p.folder[home.len()..])
        } else {
            p.folder
        };
        let args: String = p.args.chars().take(60).collect();
        println!(
            "{:<8} {:<8} {:>5}M  {:<10} {:<30} {args}",
            p.pid,
            age(p.started, now),
            p.rss / 1_000_000,
            p.what,
            folder
        );
    }
    Ok(0)
}
