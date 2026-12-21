use gpui::{Font, Pixels};

/// Font metrics of the grid.
pub(in crate::ui::element) struct Metrics {
    pub(in crate::ui::element) font: Font,
    pub(in crate::ui::element) font_size: Pixels,
    pub(in crate::ui::element) cell_width: Pixels,
    pub(in crate::ui::element) line_height: Pixels,
    /// From the top of a row: an underline and a strike-through.
    pub(in crate::ui::element) underline: Pixels,
    pub(in crate::ui::element) strike: Pixels,
}
