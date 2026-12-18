/// A repository the dialog can stash in.
pub(in crate::git::ui::stash) struct DialogRepo {
    pub(in crate::git::ui::stash) index: usize,
    pub(in crate::git::ui::stash) name: String,
    pub(in crate::git::ui::stash) branch: Option<String>,
    /// Tracked changes and untracked files.
    pub(in crate::git::ui::stash) tracked: usize,
    pub(in crate::git::ui::stash) untracked: usize,
}
