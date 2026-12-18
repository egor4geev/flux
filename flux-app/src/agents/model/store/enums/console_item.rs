use flux_agent::SavedSession;
use gpui::Entity;

use crate::agents::session::ClaudeSession;

/// A session of the console's "Now".
#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleItem {
    /// In this window: working, waiting, idle, its process maybe not started yet.
    Live(Entity<ClaudeSession>),
    /// Unloaded: no process, no chat; opening it resumes it.
    Unloaded(SavedSession),
}
