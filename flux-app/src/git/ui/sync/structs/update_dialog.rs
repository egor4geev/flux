use gpui::{Entity, FocusHandle};

use crate::git::GitStore;

/// JetBrains' Update Project question: Merge or Rebase, and "Don't show again".
pub struct UpdateDialog {
    pub(in crate::git::ui::sync) git: Entity<GitStore>,
    pub(in crate::git::ui::sync) repos: Vec<usize>,
    pub(in crate::git::ui::sync) rebase: bool,
    pub(in crate::git::ui::sync) remember: bool,
    pub(in crate::git::ui::sync) focus_handle: FocusHandle,
}
