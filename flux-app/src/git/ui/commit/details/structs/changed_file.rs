use flux_git::FileChange;

/// A changed file of the shown commits and the revisions its diff compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git::ui::commit::details) struct ChangedFile {
    pub(in crate::git::ui::commit::details) change: FileChange,
    /// The left side: the parent of the oldest shown commit that touched it.
    pub(in crate::git::ui::commit::details) from: String,
    /// The right side: the newest shown commit that touched it.
    pub(in crate::git::ui::commit::details) to: String,
}
