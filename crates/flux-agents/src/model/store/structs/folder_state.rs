use std::collections::{BTreeMap, HashMap};

use gpui::EntityId;

use crate::model::history::ChatFolder;

/// In-memory folder hierarchy and level-2 subagent parent links for the active project.
///
/// Unsent drafts (without a CLI `session_id` yet) keep bindings keyed by `EntityId` until their
/// first turn assigns a `session_id`, at which point bindings promote into the persistent
/// `session_id`-keyed maps stored in `agent-console.json`.
#[derive(Debug, Clone, Default)]
pub(in crate::model::store) struct FolderState {
    pub(in crate::model::store) folders: Vec<ChatFolder>,
    /// Cross-history mapping `session_id -> folder_id`.
    pub(in crate::model::store) session_folders: BTreeMap<String, String>,
    /// Unsent live draft mapping `entity_id -> folder_id`.
    pub(in crate::model::store) draft_folders: HashMap<EntityId, String>,
    pub(crate) subagents: BTreeMap<String, crate::model::history::SavedSubagent>,
    /// Persistent parent link `child_session_id -> parent_session_id`.
    pub(in crate::model::store) session_parents: BTreeMap<String, String>,
    /// Unsent live draft subagent link `entity_id -> parent_session_id`.
    pub(in crate::model::store) draft_parents: HashMap<EntityId, String>,
    /// Monotonic counter ensuring unique folder IDs within a process.
    pub(in crate::model::store) next_folder_seq: u64,
}
