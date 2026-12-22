/// A drawn row: its index in the plugin's rows, its depth, whether it has children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Visible {
    pub(crate) row: usize,
    pub(crate) depth: usize,
    pub(crate) has_children: bool,
}
