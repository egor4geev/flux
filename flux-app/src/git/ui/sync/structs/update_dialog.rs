use gpui::{FocusHandle, WeakEntity};

use crate::workspace::Workspace;

/// JetBrains' Update Project question: Merge or Rebase, and "Don't show again".
pub struct UpdateDialog {
    pub(in crate::git::ui::sync) workspace: WeakEntity<Workspace>,
    pub(in crate::git::ui::sync) repos: Vec<usize>,
    pub(in crate::git::ui::sync) rebase: bool,
    pub(in crate::git::ui::sync) remember: bool,
    pub(in crate::git::ui::sync) focus_handle: FocusHandle,
}
