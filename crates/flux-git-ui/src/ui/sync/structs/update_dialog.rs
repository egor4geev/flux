use gpui::{Entity, FocusHandle};

use crate::GitStore;

/// JetBrains' Update Project question: Merge or Rebase, and "Don't show again".
pub struct UpdateDialog {
    pub(in crate::ui::sync) git: Entity<GitStore>,
    pub(in crate::ui::sync) repos: Vec<usize>,
    pub(in crate::ui::sync) rebase: bool,
    pub(in crate::ui::sync) remember: bool,
    pub(in crate::ui::sync) focus_handle: FocusHandle,
}
