use std::sync::Arc;

use flux_git::{PullMode, Refs};
use gpui::{Entity, ScrollHandle, Subscription, WeakEntity};

use crate::base::input::TextInput;
use crate::git::GitStore;
use crate::workspace::Workspace;

/// "Pull to main": a remote, its branch, how to join it.
pub struct PullDialog {
    pub(in crate::git::ui::sync) workspace: WeakEntity<Workspace>,
    pub(in crate::git::ui::sync) git: Entity<GitStore>,
    pub(in crate::git::ui::sync) repo: usize,
    pub(in crate::git::ui::sync) refs: Arc<Refs>,
    pub(in crate::git::ui::sync) remote: Option<usize>,
    pub(in crate::git::ui::sync) branch: Entity<TextInput>,
    /// The remote's branches matching the field, and the highlighted one.
    pub(in crate::git::ui::sync) matches: Vec<String>,
    pub(in crate::git::ui::sync) highlighted: Option<usize>,
    /// The branch the dialog suggested: while the field holds it, the list shows every branch.
    pub(in crate::git::ui::sync) suggested: String,
    pub(in crate::git::ui::sync) mode: PullMode,
    pub(in crate::git::ui::sync) list_scroll: ScrollHandle,
    pub(in crate::git::ui::sync) _subscriptions: Vec<Subscription>,
}
