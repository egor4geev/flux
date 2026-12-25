use gpui::{Pixels, ShapedLine};

/// A display row on screen: a line, or a part of it between soft wraps.
pub struct RowLayout {
    /// The display row it is.
    pub row: usize,
    pub line: usize,
    /// The row's place in its line: 0 — the line's first row.
    pub index: usize,
    /// The columns of the line on the row: `start..end` (`end` — the next row's start, or the
    /// line's end).
    pub start: usize,
    pub end: usize,
    /// More rows of the same line follow: the line wraps after this one.
    pub wraps: bool,
    /// Where the row's text starts, from `origin.x`: the indent of a wrapped part.
    pub x: Pixels,
    pub shaped: ShapedLine,
    /// Byte offset in the row's displayed text for each of its columns (+ the end). The displayed
    /// text differs from the source: tabs are expanded to spaces.
    pub char_to_byte: Vec<usize>,
}
