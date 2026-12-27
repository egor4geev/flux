use std::ops::Range;

/// Highlighted excerpt extracted from a board's `search_text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GallerySnippet {
    pub prefix_ellipsis: bool,
    pub text: String,
    /// UTF-8 byte range inside `text` matching the search query.
    pub match_range: Range<usize>,
    pub suffix_ellipsis: bool,
}
