/// A repository the dialog can stash in.
pub(in crate::git) struct DialogRepo {
    pub(in crate::git) index: usize,
    pub(in crate::git) name: String,
    pub(in crate::git) branch: Option<String>,
    /// Tracked changes and untracked files.
    pub(in crate::git) tracked: usize,
    pub(in crate::git) untracked: usize,
}
