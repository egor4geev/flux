use crate::model::search::SearchMatch;

/// Matches from the top of the scrollback to the bottom of the screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchResults {
    pub matches: Vec<SearchMatch>,
    /// More than [`SEARCH_LIMIT`] matches: the list stops there.
    ///
    /// [`SEARCH_LIMIT`]: crate::model::search::implementations::scrollback_search::SEARCH_LIMIT
    pub truncated: bool,
}
