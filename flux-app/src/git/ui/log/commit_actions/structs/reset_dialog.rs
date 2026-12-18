use flux_git::ResetMode;
use gpui::{FocusHandle, WeakEntity};

use crate::workspace::Workspace;

/// JetBrains' "Git Reset": where the branch goes and how the files follow.
pub struct ResetDialog {
    pub(in crate::git::ui::log::commit_actions) workspace: WeakEntity<Workspace>,
    pub(in crate::git::ui::log::commit_actions) repo: usize,
    pub(in crate::git::ui::log::commit_actions) oid: String,
    pub(in crate::git::ui::log::commit_actions) branch: String,
    pub(in crate::git::ui::log::commit_actions) mode: ResetMode,
    pub(in crate::git::ui::log::commit_actions) focus_handle: FocusHandle,
}
