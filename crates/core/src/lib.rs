//! ccboard-core: reads Claude Code session logs and builds the board's state.
//! This crate has no network code (PLAN section 4).

/// The version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
