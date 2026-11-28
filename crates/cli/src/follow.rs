//! `ccboard follow`: run one follower the way the server will, printing counts only
//! (never log content). Used to measure a quiet follower's CPU and memory.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use ccboard_core::follow::watch::Watch;
use ccboard_core::follow::{Follower, Locator, Options, Target};
use ccboard_core::paths::Dirs;

/// How long to wait for a change before reading the status anyway.
const HEARTBEAT: Duration = Duration::from_secs(5);

pub fn run(session: Option<String>, project: Option<PathBuf>) -> anyhow::Result<()> {
    let dirs = Dirs::from_env();
    let target = match (session, project) {
        (Some(s), _) => Target::Explicit(s),
        (None, Some(p)) => Target::Project(p),
        (None, None) => Target::Project(std::env::current_dir()?),
    };
    let session = Locator::new(dirs.clone(), target)
        .poll()
        .context("no session found")?;
    let log_dir = session.path.parent().map(PathBuf::from).unwrap_or_default();
    let sessions_dir = dirs.claude.join("sessions");
    let watch = Watch::new(&[
        log_dir.as_path(),
        sessions_dir.as_path(),
        dirs.app.as_path(),
    ]);
    println!(
        "following {} (notifications: {})",
        session.session_id, watch.watching
    );
    let mut follower = Follower::new(session, &dirs, Options::default());
    loop {
        let batch = follower.poll();
        if !batch.events.is_empty() || batch.status.is_some() || batch.reset {
            let state = batch
                .status
                .map(|s| format!("{:?}", s.state))
                .unwrap_or_default();
            println!(
                "{} events, replay {}, reset {}, {state}",
                batch.events.len(),
                batch.replay,
                batch.reset
            );
        }
        if !follower.replaying() {
            watch.wait(HEARTBEAT);
        }
    }
}
