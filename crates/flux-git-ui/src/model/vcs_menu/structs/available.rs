/// The entries of the menu that apply; the others are dimmed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Available {
    /// Commit, Fetch, the branches, the log.
    pub(crate) repo: bool,
    /// Push, Update Project, Pull: they need a branch.
    pub(crate) branch: bool,
    /// Stash and the list of changes.
    pub(crate) changes: bool,
    /// Resolve Conflicts.
    pub(crate) resolve: bool,
    /// Continue of the operation in progress: its conflicts are resolved.
    pub(crate) proceed: bool,
    pub(crate) diff: bool,
    pub(crate) rollback: bool,
    /// History and annotations of the active file.
    pub(crate) history: bool,
    pub(crate) selection_history: bool,
}
