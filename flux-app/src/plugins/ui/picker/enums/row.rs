use gpui::SharedString;

/// A row of the list.
#[derive(Debug, PartialEq)]
pub(in crate::plugins::ui::picker) enum Row {
    /// A group's heading: not selectable.
    Heading(SharedString),
    /// An item (its index), with the characters the query matched in its label.
    Item { index: usize, positions: Vec<usize> },
}
