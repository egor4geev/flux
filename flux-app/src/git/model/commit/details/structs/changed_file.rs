use flux_git::FileChange;

/// A changed file of the shown commits and the revisions its diff compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git) struct ChangedFile {
    pub(in crate::git) change: FileChange,
    /// The left side: the parent of the oldest shown commit that touched it.
    pub(in crate::git) from: String,
    /// The right side: the newest shown commit that touched it.
    pub(in crate::git) to: String,
}
