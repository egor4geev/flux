use std::ops::Range;

use crate::model::structs::gallery_snippet::GallerySnippet;

/// One board that passed the current filters, with optional highlight ranges for title and body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GalleryMatch {
    /// Index into the source `boards` slice.
    pub board_index: usize,
    /// UTF-8 byte range inside `board.title` matching the search query, if any.
    pub title_match: Option<Range<usize>>,
    /// Excerpt from `board.search_text` when the query matched inside the board's contents.
    pub snippet: Option<GallerySnippet>,
}
