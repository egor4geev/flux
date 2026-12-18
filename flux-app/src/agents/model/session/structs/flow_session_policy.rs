use std::path::PathBuf;

/// Hardening rules enforced directly inside [`ClaudeSession`](crate::agents::session::ClaudeSession) for automated flow turns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FlowSessionPolicy {
    pub read_only: bool,
    pub tainted: bool,
    pub allow_workspace_tools: bool,
    pub origin_plugin_id: Option<String>,
    pub origin_target: Option<String>,
    /// Isolated git worktree root when running in `WorktreeCode` mode (`!read_only`).
    pub worktree_root: Option<PathBuf>,
    pub allow_git_push: bool,
    pub protected_branches: Vec<String>,
    /// The targets the flow binds, by plugin (API 0.9): the grants of the session's plugin tool
    /// calls. None for the builder and the history view.
    pub grants: std::collections::BTreeMap<String, Vec<String>>,
    /// A private step's session (API 0.9): nothing of it is kept on disk.
    pub private: bool,
}
