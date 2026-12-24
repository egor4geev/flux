use std::collections::HashSet;

/// Filter and disclosure options controlling console tree projection.
#[derive(Debug, Default, Clone)]
pub(crate) struct TreeOptions {
    pub(crate) agent_filter: Option<String>,
    /// The search: words of titles, prompts, agents and folders.
    pub(crate) query: String,
    pub(crate) now_open: bool,
    /// The open histories: folders' ids and [`ROOT_HISTORY`](crate::model::console::ROOT_HISTORY).
    pub(crate) folder_history_open: HashSet<String>,
    pub(crate) collapsed_parents: HashSet<String>,
    pub(crate) editing_folder_id: Option<String>,
}
