use flux_agent::SavedSession;
use gpui::Entity;

use crate::ClaudeStore;
use crate::session::ClaudeSession;

/// A session a call names.
pub(in crate::model::hub) enum Found {
    Live(Entity<ClaudeSession>),
    Unloaded(SavedSession, Entity<ClaudeStore>),
}
