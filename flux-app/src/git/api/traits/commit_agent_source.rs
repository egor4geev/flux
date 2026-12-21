use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::{App, EntityId, Subscription, Task};

use crate::git::api::{AgentChangelist, AgentSessionState};

/// Contract between the commit window and the window's coding agents: session changelists and the
/// default agent used to write commit messages.
pub trait CommitAgentSource: 'static {
    /// Runs `on_change` whenever sessions come or go, their changed files update, or the default
    /// agent's readiness changes.
    fn subscribe(&self, on_change: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription;

    /// Changelists of sessions in the window that have changed files.
    fn changelists(&self, cx: &App) -> Vec<AgentChangelist>;

    /// Identifiers of all sessions currently alive in the window.
    fn alive_sessions(&self, cx: &App) -> HashSet<EntityId>;

    /// Lifecycle state of `session`, or `None` if it is no longer present.
    fn session_state(&self, session: EntityId, cx: &App) -> Option<AgentSessionState>;

    /// Starts loading the next unread restored chat so its changed files become known.
    fn read_next_unread_chat(&self, cx: &mut App) -> Option<Task<()>>;

    /// Removes `paths` from `session`'s changelist (committed, rolled back, or moved to Changes).
    fn forget_changed_files(&self, session: EntityId, paths: &[PathBuf], cx: &mut App);

    /// A file's text before `session` changed it: `Some(None)` if the agent created the file,
    /// `None` if the session or file is no longer tracked.
    fn original_text(&self, session: EntityId, path: &Path, cx: &App) -> Option<Option<Arc<str>>>;

    /// Whether the default enabled agent is ready to write a commit message.
    fn is_ready(&self, cx: &App) -> bool;

    /// The default agent's factory (descriptor, capabilities, one-shot ask).
    fn factory(&self, cx: &App) -> Arc<dyn AgentFactory>;
}
