use crate::Change;

/// A change the commit takes.
pub(crate) struct Included {
    pub(crate) change: Change,
    /// Only some of its hunks.
    pub(crate) partial: bool,
    /// The old path of a rename, relative to the working tree.
    pub(crate) orig_relative: Option<String>,
}
