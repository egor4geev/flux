use gpui::Entity;

use crate::model::store::AgentStore;

/// Adapter exposing a window's [`AgentStore`] to the Git commit panel via
/// [`flux_git_ui::api::CommitAgentSource`].
pub struct CommitAgents(pub Entity<AgentStore>);
