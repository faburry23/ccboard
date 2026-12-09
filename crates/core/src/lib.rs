//! ccboard-core: reads Claude Code session logs and builds the board's state.
//! This crate has no network code (PLAN section 4).
#![warn(missing_docs)]

pub mod adapter;
pub mod diag;
pub mod export;
pub mod follow;
pub mod footprint;
pub mod hook_setup;
pub mod model;
pub mod panes;
pub mod paths;
pub mod project;
pub mod protocol;
pub mod shell;
pub mod state;
pub mod store;
pub mod taskout;
pub mod watch;

/// The version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
