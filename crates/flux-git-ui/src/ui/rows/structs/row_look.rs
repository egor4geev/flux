/// How a row stands in its list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RowLook {
    pub(crate) selected: bool,
    /// The list has the focus: the selection is in the accent, otherwise gray.
    pub(crate) focused: bool,
}
