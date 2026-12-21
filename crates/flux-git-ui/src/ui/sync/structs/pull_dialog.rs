use std::sync::Arc;

use flux_git::{PullMode, Refs};
use gpui::{Entity, ScrollHandle, Subscription};

use crate::GitStore;
use flux_base::input::TextInput;

/// "Pull to main": a remote, its branch, how to join it.
pub struct PullDialog {
    pub(in crate::ui::sync) git: Entity<GitStore>,
    pub(in crate::ui::sync) repo: usize,
    pub(in crate::ui::sync) refs: Arc<Refs>,
    pub(in crate::ui::sync) remote: Option<usize>,
    pub(in crate::ui::sync) branch: Entity<TextInput>,
    /// The remote's branches matching the field, and the highlighted one.
    pub(in crate::ui::sync) matches: Vec<String>,
    pub(in crate::ui::sync) highlighted: Option<usize>,
    /// The branch the dialog suggested: while the field holds it, the list shows every branch.
    pub(in crate::ui::sync) suggested: String,
    pub(in crate::ui::sync) mode: PullMode,
    pub(in crate::ui::sync) list_scroll: ScrollHandle,
    pub(in crate::ui::sync) _subscriptions: Vec<Subscription>,
}
