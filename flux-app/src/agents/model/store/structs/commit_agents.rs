use gpui::Entity;

use crate::agents::model::store::ClaudeStore;

/// Adapter exposing a window's [`ClaudeStore`] to the Git commit panel via
/// [`crate::git::api::CommitAgentSource`].
pub struct CommitAgents(pub Entity<ClaudeStore>);
