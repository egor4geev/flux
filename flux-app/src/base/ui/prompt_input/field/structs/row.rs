use gpui::Pixels;

// --- Geometry of the drawn rows ---

/// One drawn row: a logical line, or a part of it between soft wraps.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::base::ui::prompt_input::field) struct Row {
    /// The row's first character and the one past its last (a line break isn't in it).
    pub(in crate::base::ui::prompt_input::field) start: usize,
    pub(in crate::base::ui::prompt_input::field) end: usize,
    /// The x of every character boundary from `start` to `end`, from the row's left edge.
    pub(in crate::base::ui::prompt_input::field) xs: Vec<Pixels>,
    /// A line break follows the row (it is the last row of a line that isn't the last line).
    pub(in crate::base::ui::prompt_input::field) newline: bool,
    /// More rows of the same line follow (the line wraps here).
    pub(in crate::base::ui::prompt_input::field) wraps: bool,
}
