use crate::model::content::{Cursor, RenderCell, SelectionBounds, TermMode};

/// A snapshot of what is on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    pub columns: usize,
    pub rows: usize,
    /// How many lines the view is scrolled back into the history; 0 is the live screen.
    pub display_offset: usize,
    /// Lines of scrollback above the screen.
    pub history_size: usize,
    /// Cells to draw, row by row, left to right.
    pub cells: Vec<RenderCell>,
    pub cursor: Option<Cursor>,
    pub selection: Option<SelectionBounds>,
    pub mode: TermMode,
}
