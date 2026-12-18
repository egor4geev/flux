use crate::model::transaction::ChangeSet;
use crate::selection::Selection;

/// A text change together with the selection that should result from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub changes: ChangeSet,
    /// `None` means the selection is recomputed via [`Selection::map`].
    pub selection: Option<Selection>,
}
