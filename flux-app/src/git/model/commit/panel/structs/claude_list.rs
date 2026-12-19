use gpui::EntityId;

use crate::git::model::commit::panel::ClaudeFile;

/// An agent session with the files it changed: one changelist.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClaudeList {
    pub session: EntityId,
    pub agent_id: String,
    pub agent_name: String,
    pub title: String,
    pub files: Vec<ClaudeFile>,
}
