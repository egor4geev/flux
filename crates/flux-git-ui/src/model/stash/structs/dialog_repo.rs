/// A repository the dialog can stash in.
pub(crate) struct DialogRepo {
    pub(crate) index: usize,
    pub(crate) name: String,
    pub(crate) branch: Option<String>,
    /// Tracked changes and untracked files.
    pub(crate) tracked: usize,
    pub(crate) untracked: usize,
}
