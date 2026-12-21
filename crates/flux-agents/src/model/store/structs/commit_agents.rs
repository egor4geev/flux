use gpui::Entity;

use crate::model::store::ClaudeStore;

/// Adapter exposing a window's [`ClaudeStore`] to the Git commit panel via
/// [`flux_git_ui::api::CommitAgentSource`].
pub struct CommitAgents(pub Entity<ClaudeStore>);
