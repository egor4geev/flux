use flux_git::MergeHow;
use gpui::{Entity, FocusHandle};

use crate::GitStore;

/// "Merge into “main”": what comes in, and how.
pub struct MergeDialog {
    pub(in crate::ui::branches::dialogs) git: Entity<GitStore>,
    pub(in crate::ui::branches::dialogs) repo: usize,
    pub(in crate::ui::branches::dialogs) name: String,
    /// The current branch.
    pub(in crate::ui::branches::dialogs) into: String,
    /// How many commits come in.
    pub(in crate::ui::branches::dialogs) commits: usize,
    pub(in crate::ui::branches::dialogs) how: MergeHow,
    pub(in crate::ui::branches::dialogs) focus_handle: FocusHandle,
}
