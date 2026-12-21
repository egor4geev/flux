/// A display row of a line: its columns, where its text starts, whether the line goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowSpan {
    /// The columns of the line on the row: `start..end` (`end` — the next row's start, or the
    /// line's end).
    pub start: usize,
    pub end: usize,
    /// Where the row's text starts, from the text's left edge (the indent of a wrapped part).
    pub x: f32,
    /// The display column at `start`: the row's tabs expand from it.
    pub display: u32,
    /// More rows of the same line follow.
    pub wraps: bool,
}
