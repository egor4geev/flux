use flux_agent::ModeRole;
use serde::{Deserialize, Serialize};

/// Concrete permission profile Flux enforces on an agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveAgentPolicy {
    /// Semantic mode role requested from the agent factory (`ModeRole::Default` for read-only
    /// runs so every tool call not blocked at CLI level goes through Flux's permission handler,
    /// or `AcceptEdits` for worktree code).
    pub mode_role: ModeRole,
    /// Whether file edits inside the isolated worktree are allowed.
    pub allow_file_edits: bool,
    /// Whether shell commands with side effects are allowed (inside the isolated worktree).
    pub allow_shell_writes: bool,
    /// Whether `git push` is permitted without explicit human approval.
    pub allow_git_push: bool,
    /// Branches that must never be pushed to autonomously.
    pub protected_branches: Vec<String>,
    /// Mirrors whether this session is tainted by foreign text.
    pub tainted_by_foreign_text: bool,
    /// Originating plugin ID for pinning plugin read tools in tainted sessions.
    #[serde(default)]
    pub origin_plugin_id: Option<String>,
    /// Originating chat/task target for pinning plugin read tools in tainted sessions.
    #[serde(default)]
    pub origin_target: Option<String>,
    /// Target chat/task allowed for autonomous write tools in read-only tainted sessions
    /// (only `Some` when read-only, tainted, and flow confirmed full autonomy).
    pub allowed_autonomous_target: Option<String>,
}
