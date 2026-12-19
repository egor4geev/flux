use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use gpui::EntityId;

/// The agent changelists as the tree uses them: the sessions in order and the session that owns
/// each file — the one that changed it last.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ClaudeGroups {
    /// `(session_id, agent_id, agent_name, title)`.
    pub sessions: Vec<(EntityId, String, String, String)>,
    /// A file (canonical, and as the agent wrote it) → its session.
    pub(in crate::git::model::commit::panel) owners: HashMap<PathBuf, (EntityId, SystemTime)>,
}
