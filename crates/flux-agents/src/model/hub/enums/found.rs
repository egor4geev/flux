use flux_agent::SavedSession;
use gpui::Entity;

use crate::AgentStore;
use crate::session::AgentSession;

/// A session a call names.
pub(in crate::model::hub) enum Found {
    Live(Entity<AgentSession>),
    Unloaded(SavedSession, Entity<AgentStore>),
}
