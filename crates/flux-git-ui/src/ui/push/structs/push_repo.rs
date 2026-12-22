use flux_git::{CommitInfo, Remote, Repo};
use gpui::{Entity, Task};

use flux_base::input::TextInput;

/// A repository in the dialog.
pub(in crate::ui::push) struct PushRepo {
    /// Index in `GitStore::repos`.
    pub(in crate::ui::push) index: usize,
    pub(in crate::ui::push) repo: Repo,
    pub(in crate::ui::push) name: String,
    /// The local branch; `None` — detached HEAD.
    pub(in crate::ui::push) branch: Option<String>,
    /// What goes: `HEAD` for the current branch, `refs/heads/<branch>` for another one.
    pub(in crate::ui::push) local_rev: String,
    /// `origin/main`, if the branch has one.
    pub(in crate::ui::push) upstream: Option<String>,
    pub(in crate::ui::push) remotes: Vec<Remote>,
    pub(in crate::ui::push) remote: Option<usize>,
    pub(in crate::ui::push) target: Entity<TextInput>,
    /// The remote has the target branch.
    pub(in crate::ui::push) exists: bool,
    pub(in crate::ui::push) commits: Vec<CommitInfo>,
    /// Pushed with the others.
    pub(in crate::ui::push) checked: bool,
    pub(in crate::ui::push) loading: bool,
    pub(in crate::ui::push) error: Option<String>,
    pub(in crate::ui::push) reload: Option<Task<()>>,
}
