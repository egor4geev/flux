use std::collections::HashSet;

/// Which of the log's commits are in the history of HEAD, found while the pages come: the log goes from children to
/// parents, so every page goes on from the parents the ones before it left ([`Reach::extend`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct Reach {
    pub(in crate::model::log::view) head: Option<String>,
    /// The commits HEAD leads to that haven't come yet.
    pub(in crate::model::log::view) awaited: HashSet<String>,
    /// By row.
    pub(in crate::model::log::view) rows: Vec<bool>,
}
