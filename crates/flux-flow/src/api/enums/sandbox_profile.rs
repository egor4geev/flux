use serde::{Deserialize, Serialize};

/// Sandbox profile configured on an agent node.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SandboxProfile {
    /// Read-only code inspection; no file edits, no shell writes, no git push.
    #[default]
    ReadOnly,
    /// Planning mode (`ModeRole::Plan`); read-only analysis and plans.
    Plan,
    /// Code editing inside an isolated `git worktree`.
    WorktreeCode,
}
