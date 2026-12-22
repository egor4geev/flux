use crate::model::transaction::Operation;

/// A single edit: replace the characters `from..to` with `text` (`None` means just delete).
pub type Change = (usize, usize, Option<String>);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeSet {
    pub(in crate::model::transaction) ops: Vec<Operation>,
    /// Document length before the change is applied, in characters.
    pub(in crate::model::transaction) len: usize,
    /// Document length after the change is applied, in characters.
    pub(in crate::model::transaction) len_after: usize,
}
