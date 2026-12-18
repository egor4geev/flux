/// A drawn row: its index in the plugin's rows, its depth, whether it has children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::plugins::ui::view) struct Visible {
    pub(in crate::plugins::ui::view) row: usize,
    pub(in crate::plugins::ui::view) depth: usize,
    pub(in crate::plugins::ui::view) has_children: bool,
}
