use crate::git::model::commit::panel::{RowKey, RowKind};

/// A visible row of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub key: RowKey,
    pub depth: usize,
    pub kind: RowKind,
    /// The changes under the row (indices into the change list): the file itself, or everything
    /// inside a node.
    pub files: Vec<usize>,
    pub expanded: bool,
}
