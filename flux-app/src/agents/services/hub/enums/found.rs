use flux_agent::SavedSession;
use gpui::Entity;

use crate::agents::ClaudeStore;
use crate::agents::session::ClaudeSession;

/// A session a call names.
pub(in crate::agents::services::hub) enum Found {
    Live(Entity<ClaudeSession>),
    Unloaded(SavedSession, Entity<ClaudeStore>),
}
