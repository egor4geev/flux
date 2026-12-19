/// A drawn row: its index in the plugin's rows, its depth, whether it has children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::plugins) struct Visible {
    pub(in crate::plugins) row: usize,
    pub(in crate::plugins) depth: usize,
    pub(in crate::plugins) has_children: bool,
}
