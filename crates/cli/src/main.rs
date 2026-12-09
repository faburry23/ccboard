//! The `ccboard` command.

/// The program chooses the allocator; the core, a library, takes no side. mimalloc gives
/// freed memory back and fragments less than macOS's malloc: opening a 228 MB session
/// leaves 150 MB less RSS behind (docs/MEASURE.md 9.7, Decisions log 2026-12-03).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod audit;
mod config;
mod debug;
mod follow;
mod frames;
mod hook;
mod import;
mod init;
mod measure;
mod panes;
mod ps;
mod queries;
mod serve;
mod status;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// A live monitor for Claude Code sessions.
#[derive(Parser)]
#[command(name = "ccboard", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Which session a command is about.
#[derive(clap::Args, Clone, Default)]
pub struct Which {
    /// The project folder (default: the current folder).
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
    /// The newest session in any project.
    #[arg(long)]
    any: bool,
    /// One specific session: an id or a log path.
    #[arg(long, value_name = "ID|PATH")]
    session: Option<String>,
}

#[derive(Subcommand)]
enum Command {
    /// Claude's state in one line; the exit code is the state (0 working, 1 your turn,
    /// 2 needs approval, 3 needs input, 4 not running, 5 no session, 6 an error).
    Status(status::Args),
    /// Archived sessions.
    Sessions(queries::SessionsArgs),
    /// Search every archived session: commands, files, prompts, answers, notes.
    Grep(queries::GrepArgs),
    /// Per day and project: turns, cost, working and waiting time, failures, tests.
    Stats(queries::StatsArgs),
    /// Earlier sessions that changed a file.
    History(queries::HistoryArgs),
    /// Commands you approved by hand, and the allow rules to paste.
    Approvals(queries::ApprovalsArgs),
    /// Export a session as Markdown, HTML, JSON or a review.
    Export(queries::ExportArgs),
    /// Remove stale lock files, and old archived sessions when asked.
    Clean(queries::CleanArgs),
    /// Serve the board on this machine (and, with --tailscale, your tailnet).
    Serve(serve::Args),
    /// Rebuild the database from the archive.
    Reindex,
    /// Run a read-only SQL query on the database (see docs/SCHEMA.md).
    Query(queries::QueryArgs),
    /// The ccboard processes running on this machine (and stopping them).
    Ps(ps::Args),
    /// The hook Claude Code runs (reads JSON on stdin, prints nothing, exits 0).
    Hook(hook::Args),
    /// Show the hook registration for Claude Code's settings, and add it if you say so.
    Init(init::Args),
    /// Everything ccboard reads, writes and listens on, with the real paths.
    Audit,
    /// Copy the previous tool's archive, notes, bookmarks, layouts and keys (asks first).
    ImportCcview(import::Args),
    /// Install, list and remove your own panes; `dev` while you write one.
    #[command(subcommand, alias = "pane")]
    Panes(panes::Panes),
    /// Sample CPU and memory of every ccboard process (and Claude Code) for a while.
    Measure(measure::Args),
    /// Settings and saved layouts as a file: `config export <file>`, `config import <file>`.
    #[command(subcommand)]
    Config(config::Config),
    /// The debug log: `debug on`, `debug off` (from the next start), `debug send` (the logs
    /// in one file on the Desktop, to send with a report).
    #[command(subcommand)]
    Debug(debug::Debug),
    /// The frames a board gets for a log, as JSON (for the board's tests).
    #[command(hide = true)]
    DumpFrames {
        /// The log.
        log: PathBuf,
    },
    /// Follow a session and print one line of counts per batch (for measuring).
    #[command(hide = true)]
    Follow {
        /// A session id or log path; default: the session of the current folder.
        #[arg(long)]
        session: Option<String>,
        /// The project folder; default: the current folder.
        #[arg(long)]
        project: Option<PathBuf>,
    },
}

fn run(command: Command) -> anyhow::Result<u8> {
    Ok(match command {
        Command::Status(a) => status::run(&a)?,
        Command::Sessions(a) => queries::sessions(&a)?,
        Command::Grep(a) => queries::grep(&a)?,
        Command::Stats(a) => queries::stats(&a)?,
        Command::History(a) => queries::history(&a)?,
        Command::Approvals(a) => queries::approvals(&a)?,
        Command::Export(a) => queries::export(&a)?,
        Command::Clean(a) => queries::clean(&a)?,
        Command::Serve(a) => serve::run(&a)?,
        Command::Reindex => queries::reindex()?,
        Command::Query(a) => queries::query(&a)?,
        Command::Ps(a) => ps::run(&a)?,
        Command::Hook(a) => hook::run(&a),
        Command::Init(a) => init::run(&a)?,
        Command::Audit => audit::run()?,
        Command::Panes(p) => panes::run(&p)?,
        Command::Config(c) => config::run(&c)?,
        Command::Debug(d) => debug::run(&d)?,
        Command::ImportCcview(a) => import::run(&a)?,
        Command::Measure(a) => {
            measure::run(&a)?;
            0
        }
        Command::DumpFrames { log } => frames::run(&log)?,
        Command::Follow { session, project } => {
            follow::run(session, project)?;
            0
        }
    })
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // the hook must stay silent and under 50 ms: it never opens the debug log
    let logging = !matches!(cli.command, Command::Hook(_))
        && ccboard_core::paths::debug_log(&ccboard_core::paths::app_dir(), env!("CCBOARD_COMMIT"));
    // `status` says Claude's state in its exit code, 1 being "your turn": its errors exit
    // 6, every other command's 1 (review SYS-19)
    let failed = if matches!(cli.command, Command::Status(_)) {
        status::ERROR
    } else {
        1
    };
    let code = match run(cli.command) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            tracing::warn!(error = format!("{err:#}"), "command failed");
            eprintln!("ccboard: {err:#}");
            ExitCode::from(failed)
        }
    };
    // a clean end: the next start does not report this run as one that never quit
    if logging {
        ccboard_core::diag::close_run(&ccboard_core::paths::app_dir());
    }
    code
}
