use flux_term::TermMode;
use gpui::{Pixels, Point};

/// The grid's geometry in the last frame: the mouse and the IME map window points to cells with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalLayout {
    /// Top-left corner of the grid in window coordinates.
    pub origin: Point<Pixels>,
    pub cell_width: Pixels,
    pub line_height: Pixels,
    pub columns: usize,
    pub rows: usize,
    /// How far back the view was scrolled: viewport row `r` shows grid line `r - display_offset`.
    pub display_offset: usize,
    /// The cursor cell (viewport row, column), when it is on screen.
    pub cursor: Option<(usize, usize)>,
    /// The terminal modes in that frame: whether the program takes the mouse.
    pub mode: TermMode,
}
