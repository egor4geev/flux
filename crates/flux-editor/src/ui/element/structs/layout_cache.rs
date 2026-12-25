use gpui::{Bounds, Pixels, Point};

use crate::ui::element::{LineRows, RowLayout};

/// Layout of the visible part from the previous frame: the mouse and IME use it to convert pixels
/// to text positions and back.
pub struct LayoutCache {
    pub text_bounds: Bounds<Pixels>,
    pub line_height: Pixels,
    /// Screen coordinates of the start of display row 0 (accounting for scroll).
    pub origin: Point<Pixels>,
    /// The first line with a row on screen (its first row may be above it).
    pub first_line: usize,
    /// The first display row on screen.
    pub first_row: usize,
    /// The rows of text on screen, top to bottom: from `first_row` on, but for the empty rows a host
    /// keeps among them.
    pub rows: Vec<RowLayout>,
    /// The lines with rows on screen, from `first_line` on, but for those a host hides.
    pub(in crate::ui::element) lines: Vec<LineRows>,
}
