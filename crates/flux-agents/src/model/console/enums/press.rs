/// How a button of the console was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    /// The number keys mean the buttons of the selected row.
    Key,
    /// What is under the pointer moves with every row above it.
    Click,
}
