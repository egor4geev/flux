/// A row of the list of values, by its place among those of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::debug::ui::panel) enum ValueRow {
    Variable(usize),
    /// The title over the watches.
    Watches,
    Watch(usize),
    /// The field for one more.
    AddWatch,
}
