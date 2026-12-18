use flux_search::GrepSummary;

/// Search state, for the status in the header and for the empty list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::search::ui::project_search) enum Status {
    /// The query is empty.
    Idle,
    NoRoot,
    Searching,
    Done(GrepSummary),
    Error(String),
}
