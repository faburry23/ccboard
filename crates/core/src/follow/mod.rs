//! Following a session: find its log, read new lines as they appear, run the adapter,
//! read Claude's live status (PLAN 7.2).

pub mod follower;
pub mod locator;
pub mod status;
pub mod tailer;
pub mod wake;
pub mod watch;

pub use follower::{Batch, Follower, Options, Reread, RereadPlan, TurnStart};
pub use locator::{Locator, Session, Source, Target};
pub use status::{LiveSession, LiveState, LiveStatus, live_sessions};
