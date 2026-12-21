//! The index of a scope in a theme.

/// A theme scope index: the position of the name in the list passed to [`HighlightMap::new`](crate::HighlightMap::new).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Highlight(pub usize);
