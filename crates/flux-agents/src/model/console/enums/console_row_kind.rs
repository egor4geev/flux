use crate::model::console::AggregateStatus;

/// Structural role of a projected console row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConsoleRowKind {
    Folder {
        folder_id: String,
        name: String,
        collapsed: bool,
        aggregate: AggregateStatus,
    },
    FolderHistory {
        folder_id: String,
        count: usize,
        open: bool,
        aggregate: AggregateStatus,
    },
    Session {
        folder_id: Option<String>,
        folder_name: Option<String>,
        parent_title: Option<String>,
        subagent_count: usize,
        subagents_collapsed: bool,
        subagent_aggregate: AggregateStatus,
        in_folder: bool,
        is_active: bool,
        parent_key: Option<String>,
    },
    Subagent {
        parent_key: String,
        folder_id: Option<String>,
        in_folder: bool,
        is_active: bool,
    },
}
