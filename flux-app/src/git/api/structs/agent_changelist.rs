use gpui::EntityId;

use crate::git::api::AgentChangedFile;

/// One agent session's changelist shown in the commit window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentChangelist {
    pub session: EntityId,
    pub agent_id: String,
    pub agent_name: String,
    pub title: String,
    pub files: Vec<AgentChangedFile>,
}
