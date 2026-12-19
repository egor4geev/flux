use crate::git::Change;

/// A change the commit takes.
pub(in crate::git) struct Included {
    pub(in crate::git) change: Change,
    /// Only some of its hunks.
    pub(in crate::git) partial: bool,
    /// The old path of a rename, relative to the working tree.
    pub(in crate::git) orig_relative: Option<String>,
}
