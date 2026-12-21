use std::path::PathBuf;

use flux_agent::ModeRole;
use gpui::EntityId;

/// Ownership and isolation metadata for a level-2 subagent session spawned by a parent agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentPolicy {
    /// Persistent CLI session ID of the parent agent.
    pub parent_session_id: String,
    /// Live GPUI entity ID of the parent session in this window, if currently open.
    pub parent_entity_id: Option<EntityId>,
    /// Optional isolated git worktree root assigned to this subagent.
    pub worktree_path: Option<PathBuf>,
    /// Permission mode role chosen when spawning the subagent.
    pub mode_role: ModeRole,
}
