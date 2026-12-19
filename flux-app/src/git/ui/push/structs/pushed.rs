use flux_git::Repo;

/// What goes from a repository: its branch (and how to name it in `git log`) and the upstream.
pub(in crate::git::ui::push) struct Pushed {
    pub(in crate::git::ui::push) index: usize,
    pub(in crate::git::ui::push) repo: Repo,
    pub(in crate::git::ui::push) branch: Option<String>,
    pub(in crate::git::ui::push) upstream: Option<String>,
    pub(in crate::git::ui::push) local_rev: String,
}
