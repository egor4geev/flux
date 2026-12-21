use std::collections::HashSet;

/// Filter and disclosure options controlling console tree projection.
#[derive(Debug, Default, Clone)]
pub(crate) struct TreeOptions {
    pub(crate) agent_filter: Option<String>,
    pub(crate) now_open: bool,
    pub(crate) recent_open: bool,
    pub(crate) week_open: bool,
    pub(crate) all_open: bool,
    pub(crate) show_archived: bool,
    pub(crate) query: String,
    pub(crate) folder_history_open: HashSet<String>,
    pub(crate) collapsed_parents: HashSet<String>,
    pub(crate) editing_folder_id: Option<String>,
}
