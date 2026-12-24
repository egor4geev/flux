use flux_git::CommitInfo;
use gpui::{Entity, FocusHandle};

use crate::GitStore;

/// "Rebase onto “main”": the commits that move on top of it.
pub struct RebaseOntoDialog {
    pub(in crate::ui::branches::dialogs) git: Entity<GitStore>,
    pub(in crate::ui::branches::dialogs) repo: usize,
    /// The current branch.
    pub(in crate::ui::branches::dialogs) branch: String,
    pub(in crate::ui::branches::dialogs) onto: String,
    /// The branch's own commits, newest first; none — it simply moves forward.
    pub(in crate::ui::branches::dialogs) commits: Vec<CommitInfo>,
    pub(in crate::ui::branches::dialogs) focus_handle: FocusHandle,
}
