//! The `ccboard` command.

mod follow;
mod measure;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// A live monitor for Claude Code sessions.
#[derive(Parser)]
#[command(name = "ccboard", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sample CPU and memory of every ccboard process (and Claude Code) for a while.
    Measure(measure::Args),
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

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Measure(args) => measure::run(&args),
        Command::Follow { session, project } => follow::run(session, project),
    }
}
