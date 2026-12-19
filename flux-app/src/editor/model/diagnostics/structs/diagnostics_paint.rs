use gpui::{Hsla, Pixels, Point};

/// Diagnostics of the visible lines, ready to paint.
#[derive(Default)]
pub struct DiagnosticsPaint {
    /// Wavy underlines (origin, width, color), the most severe painted last (on top).
    pub(in crate::editor::model::diagnostics) underlines: Vec<(Point<Pixels>, Pixels, Hsla)>,
    pub(in crate::editor::model::diagnostics) first_line: usize,
    /// For each visible line where a problem starts, the color of the worst one: its line number is
    /// drawn in it (a mark beside the number would not fit the gutter of a long file).
    pub(in crate::editor::model::diagnostics) numbers: Vec<Option<Hsla>>,
}
