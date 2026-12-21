use flux_git::ResetMode;
use gpui::{Entity, FocusHandle};

use crate::git::GitStore;

/// JetBrains' "Git Reset": where the branch goes and how the files follow.
pub struct ResetDialog {
    pub(in crate::git::ui::log::commit_actions) git: Entity<GitStore>,
    pub(in crate::git::ui::log::commit_actions) repo: usize,
    pub(in crate::git::ui::log::commit_actions) oid: String,
    pub(in crate::git::ui::log::commit_actions) branch: String,
    pub(in crate::git::ui::log::commit_actions) mode: ResetMode,
    pub(in crate::git::ui::log::commit_actions) focus_handle: FocusHandle,
}
