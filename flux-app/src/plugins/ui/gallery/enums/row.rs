use gpui::SharedString;

/// A row of the grid.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::plugins::ui::gallery) enum Row {
    /// A group's heading.
    Heading(SharedString),
    /// Squares: the items' indices.
    Squares(std::ops::Range<usize>),
}
