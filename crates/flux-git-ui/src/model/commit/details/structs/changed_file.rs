use flux_git::FileChange;

/// A changed file of the shown commits and the revisions its diff compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChangedFile {
    pub(crate) change: FileChange,
    /// The left side: the parent of the oldest shown commit that touched it.
    pub(crate) from: String,
    /// The right side: the newest shown commit that touched it.
    pub(crate) to: String,
}
