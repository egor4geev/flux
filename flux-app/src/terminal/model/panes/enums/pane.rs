use crate::terminal::model::panes::Split;

/// A node of the pane tree: a terminal (generic only for the tests), or a split.
pub(crate) enum Pane<T> {
    Leaf(T),
    Split(Split<T>),
}
