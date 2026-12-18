use gpui::{Font, Pixels};

/// Font metrics of the grid.
pub(in crate::terminal::ui::element) struct Metrics {
    pub(in crate::terminal::ui::element) font: Font,
    pub(in crate::terminal::ui::element) font_size: Pixels,
    pub(in crate::terminal::ui::element) cell_width: Pixels,
    pub(in crate::terminal::ui::element) line_height: Pixels,
    /// From the top of a row: an underline and a strike-through.
    pub(in crate::terminal::ui::element) underline: Pixels,
    pub(in crate::terminal::ui::element) strike: Pixels,
}
