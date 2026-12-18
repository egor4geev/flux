//! A session the Claude console acts on, live or saved (`agents::console`).

use flux_agent::SavedSession;
use gpui::Entity;

use crate::agents::session::ClaudeSession;

/// A session the console acts on: a live one (its process may be running or not yet started) or
/// a saved one (unloaded, or from the history).
#[derive(Clone, Debug, PartialEq)]
pub enum SessionRef {
    Live(Entity<ClaudeSession>),
    Saved(SavedSession),
}
