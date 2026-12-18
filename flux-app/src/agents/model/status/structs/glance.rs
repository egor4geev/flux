use std::time::Instant;

use flux_agent::EntryId;

use crate::agents::model::status::{GlanceState, Running};

/// What a session does right now, read from its model.
#[derive(Debug, Clone, PartialEq)]
pub struct Glance {
    pub state: GlanceState,
    /// Working since: the turn's clock (the line under the conversation counts the same).
    pub since: Option<Instant>,
    /// A command of Claude that runs (Bash), the newest.
    pub command: Option<Running>,
    /// Subagents that run (Agent calls of the conversation, not nested ones).
    pub agents: Vec<Running>,
    /// Background tasks still running (commands and subagents started in the background).
    pub background: usize,
    /// What waits for the user: the question, or the tool and what it would do.
    pub waiting: Option<String>,
    /// Where a click goes: what waits, else the command, else a subagent.
    pub target: Option<EntryId>,
}
