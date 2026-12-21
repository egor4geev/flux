use std::path::PathBuf;

use gpui::{Entity, FocusHandle, Subscription};

use crate::repository::GitStore;
use crate::ui::merge::State;

pub struct MergeView {
    pub(in crate::ui::merge) repo: usize,
    pub(in crate::ui::merge) path: PathBuf,
    /// The path as the git hub knows it (canonical).
    pub(in crate::ui::merge) key: PathBuf,
    /// Relative to the repository's working tree.
    pub(in crate::ui::merge) relative: Option<String>,
    pub(in crate::ui::merge) git: Entity<GitStore>,
    pub(in crate::ui::merge) state: State,
    /// The result differs from how the tool opened it.
    pub(in crate::ui::merge) modified: bool,
    /// The file was seen conflicted: when it stops being so, the tab closes.
    pub(in crate::ui::merge) was_conflicted: bool,
    /// Apply or Accept is running: the watcher leaves the tab alone meanwhile.
    pub(in crate::ui::merge) finishing: bool,
    pub(in crate::ui::merge) focus_handle: FocusHandle,
    pub(in crate::ui::merge) _subscriptions: Vec<Subscription>,
}
