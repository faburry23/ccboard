//! Watchers: they read events and return findings (PLAN 7.4). The follower runs them on
//! every batch and appends their findings to the event stream, so every pane, export
//! and status sees the same findings. Nothing here acts on Claude.

pub mod claims;
pub mod loops;
pub mod risk;
pub mod rules;
pub mod secrets;
pub mod shell;

use crate::model::Event;

/// The watchers, run in this order.
#[derive(Debug, Default)]
pub struct Watchers {
    /// Dangerous commands.
    pub risk: risk::RiskWatch,
    /// Secrets in the log.
    pub secrets: secrets::SecretsWatch,
    /// Unverified claims.
    pub claims: claims::ClaimsWatch,
    /// Going round in circles (phase 9.2e).
    pub loops: loops::LoopsWatch,
}

impl Watchers {
    /// Watchers whose risk watcher also reads the user's rules in `app_dir` (step 6.1).
    pub fn with_rules(app_dir: &std::path::Path) -> Self {
        let mut w = Self::default();
        w.risk.rules = Some(app_dir.join(rules::FILE));
        w
    }

    /// Finding events for these events; `project` is the session's folder.
    pub fn feed(&mut self, events: &[Event], project: Option<&str>) -> Vec<Event> {
        let mut out = self.risk.feed(events, project);
        out.extend(self.secrets.feed(events));
        out.extend(self.claims.feed(events));
        out.extend(self.loops.feed(events));
        out
    }
}
