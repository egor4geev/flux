use std::sync::Arc;

/// A path's match against the query of a [`PathMatcher`](crate::PathMatcher).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathMatch {
    /// The path relative to the project root, with `/` as the separator.
    pub path: Arc<str>,
    /// Matched characters: `char` indices into `path`, ascending, without duplicates.
    pub positions: Vec<usize>,
}
