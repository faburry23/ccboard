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

/// The setting for a new session starting while a window shows one: `switch`, `ask`
/// (the default) or `stay` (FLW-5). The board reads it; the core only stores it.
pub const ON_NEW_SESSION: &str = "follow.on_new_session";
/// The setting for the session on the board ending while another runs: `switch`, `ask`
/// (the default, owner's note 19) or `stay` (FLW-5).
pub const ON_SESSION_END: &str = "follow.on_session_end";
