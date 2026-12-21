//! How a selected text joins the one before it in what's copied (`base::selection`).

/// How a text joins the one before it in what's copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    /// A new block: an empty line between (paragraphs, headings, code).
    Block,
    /// A new line (the next list item, the next row of a table).
    Line,
    /// The next cell of a table's row: a tab.
    Cell,
}
