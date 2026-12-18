use crate::Highlight;

/// A capture with an already resolved scope, in bytes.
#[derive(Debug, Clone, Copy)]
pub(in crate::model::highlight) struct Capture {
    pub(in crate::model::highlight) start: usize,
    pub(in crate::model::highlight) end: usize,
    /// Tree node (`Node::id`).
    pub(in crate::model::highlight) node: usize,
    pub(in crate::model::highlight) highlight: Highlight,
}
