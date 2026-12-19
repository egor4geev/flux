/// Matches found by the find bar: in ascending order, non-overlapping; `active` is the current one
/// (drawn brighter). The editor owns them: it draws them and shifts them with its own edits until
/// fresh search results arrive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchHighlights {
    pub matches: Vec<std::ops::Range<usize>>,
    pub active: Option<usize>,
}
