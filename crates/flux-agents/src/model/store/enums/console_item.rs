use flux_agent::SavedSession;
use gpui::Entity;

use crate::session::AgentSession;

/// A session of the console's "Now".
#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleItem {
    /// In this window: working, waiting, idle, its process maybe not started yet.
    Live(Entity<AgentSession>),
    /// Unloaded: no process, no chat; opening it resumes it.
    Unloaded(SavedSession),
}
