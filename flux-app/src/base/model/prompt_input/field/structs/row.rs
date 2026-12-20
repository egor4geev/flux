use gpui::Pixels;

// --- Geometry of the drawn rows ---

/// One drawn row: a logical line, or a part of it between soft wraps.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::base) struct Row {
    /// The row's first character and the one past its last (a line break isn't in it).
    pub(in crate::base) start: usize,
    pub(in crate::base) end: usize,
    /// The x of every character boundary from `start` to `end`, from the row's left edge.
    pub(in crate::base) xs: Vec<Pixels>,
    /// A line break follows the row (it is the last row of a line that isn't the last line).
    pub(in crate::base) newline: bool,
    /// More rows of the same line follow (the line wraps here).
    pub(in crate::base) wraps: bool,
}
