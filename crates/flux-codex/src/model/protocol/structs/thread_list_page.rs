use crate::model::protocol::ListedThread;

/// Parsed page from `thread/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadListPage {
    pub threads: Vec<ListedThread>,
    pub next_cursor: Option<String>,
}
