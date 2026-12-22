use flux_git::Repo;

/// What goes from a repository: its branch (and how to name it in `git log`) and the upstream.
pub(in crate::ui::push) struct Pushed {
    pub(in crate::ui::push) index: usize,
    pub(in crate::ui::push) repo: Repo,
    pub(in crate::ui::push) branch: Option<String>,
    pub(in crate::ui::push) upstream: Option<String>,
    pub(in crate::ui::push) local_rev: String,
}
