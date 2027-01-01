use gpui::{Font, Pixels};

/// Font metrics of the grid.
pub(crate) struct Metrics {
    pub(in crate::ui::element) font: Font,
    pub(in crate::ui::element) font_size: Pixels,
    pub(crate) cell_width: Pixels,
    pub(crate) line_height: Pixels,
    /// From the top of a row: an underline and a strike-through.
    pub(in crate::ui::element) underline: Pixels,
    pub(in crate::ui::element) strike: Pixels,
}
