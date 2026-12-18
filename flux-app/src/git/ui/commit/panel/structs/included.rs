use crate::git::Change;

/// A change the commit takes.
pub(in crate::git::ui::commit::panel) struct Included {
    pub(in crate::git::ui::commit::panel) change: Change,
    /// Only some of its hunks.
    pub(in crate::git::ui::commit::panel) partial: bool,
    /// The old path of a rename, relative to the working tree.
    pub(in crate::git::ui::commit::panel) orig_relative: Option<String>,
}
