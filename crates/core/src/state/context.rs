//! What Claude has loaded: model, modes, MCP servers, skills, instruction files,
//! agents, environment; and how many secrets were seen.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Delta, Slice, set};
use crate::model::{ContextKind, Event, EventBody, FindingKind};

/// The context slice.
#[derive(Debug, Default, Serialize)]
pub struct Context {
    /// The model's name.
    pub model: Option<String>,
    /// The model id.
    pub model_id: Option<String>,
    /// The mode.
    pub mode: Option<String>,
    /// The permission mode.
    pub permission: Option<String>,
    /// MCP servers connected.
    pub mcp: BTreeSet<String>,
    /// Skills available.
    pub skills: Vec<String>,
    /// Skills used, in order of first use.
    pub skills_used: Vec<String>,
    /// Instruction files loaded.
    pub instructions: Vec<String>,
    /// Agents available.
    pub agents: BTreeSet<String>,
    /// Facts about the environment ("platform: darwin").
    pub environment: Vec<String>,
    /// Secrets seen in the session.
    pub secrets: u32,
}

impl Slice for Context {
    const NAME: &'static str = "context";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        match &event.body {
            EventBody::Finding(f) if f.kind == FindingKind::Secret => self.secrets += 1,
            EventBody::ContextInfo(c) => {
                let first = c.items.first().cloned();
                match c.kind {
                    ContextKind::Model => {
                        (self.model, self.model_id) = (first, Some(c.text.clone()))
                    }
                    ContextKind::Mode => self.mode = first,
                    ContextKind::Permission => self.permission = first,
                    ContextKind::Skills => self.skills = c.items.clone(),
                    ContextKind::SkillUsed => {
                        for s in &c.items {
                            if !self.skills_used.contains(s) {
                                self.skills_used.push(s.clone());
                            }
                        }
                    }
                    ContextKind::Mcp => apply_delta(&mut self.mcp, &c.items, &c.removed),
                    ContextKind::Agents => apply_delta(&mut self.agents, &c.items, &c.removed),
                    ContextKind::Instructions => self.instructions = c.items.clone(),
                    ContextKind::Environment => self.environment = c.items.clone(),
                }
            }
            _ => return Vec::new(),
        }
        vec![set(Self::NAME, &*self)]
    }
}

fn apply_delta(set: &mut BTreeSet<String>, added: &[String], removed: &[String]) {
    set.extend(added.iter().cloned());
    for r in removed {
        set.remove(r);
    }
}
