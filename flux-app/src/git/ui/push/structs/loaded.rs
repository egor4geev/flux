use flux_git::{CommitInfo, Remote};

/// What the dialog reads about a repository in the background.
pub(in crate::git::ui::push) struct Loaded {
    pub(in crate::git::ui::push) remotes: Vec<Remote>,
    pub(in crate::git::ui::push) remote: Option<usize>,
    pub(in crate::git::ui::push) target: String,
    pub(in crate::git::ui::push) exists: bool,
    pub(in crate::git::ui::push) commits: Vec<CommitInfo>,
    pub(in crate::git::ui::push) error: Option<String>,
}
