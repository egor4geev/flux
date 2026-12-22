use flux_core::{ChangeSet, Rope};

/// The text a request was made for, and the changes since: maps positions of the answer to the
/// current text.
#[derive(Clone)]
pub struct Origin {
    pub(crate) text: Rope,
    pub(crate) changes: Vec<ChangeSet>,
}
