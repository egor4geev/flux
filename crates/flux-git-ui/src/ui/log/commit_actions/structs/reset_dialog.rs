use flux_git::ResetMode;
use gpui::{Entity, FocusHandle};

use crate::GitStore;

/// JetBrains' "Git Reset": where the branch goes and how the files follow.
pub struct ResetDialog {
    pub(in crate::ui::log::commit_actions) git: Entity<GitStore>,
    pub(in crate::ui::log::commit_actions) repo: usize,
    pub(in crate::ui::log::commit_actions) oid: String,
    pub(in crate::ui::log::commit_actions) branch: String,
    pub(in crate::ui::log::commit_actions) mode: ResetMode,
    /// The commit's subject and how many commits leave the branch; `None` — not read yet.
    pub(in crate::ui::log::commit_actions) leaving: Option<(String, usize)>,
    pub(in crate::ui::log::commit_actions) focus_handle: FocusHandle,
}
