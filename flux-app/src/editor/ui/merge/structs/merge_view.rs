use std::path::PathBuf;

use gpui::{Entity, FocusHandle, Subscription};

use crate::editor::repository::GitStore;
use crate::editor::ui::merge::State;

pub struct MergeView {
    pub(in crate::editor::ui::merge) repo: usize,
    pub(in crate::editor::ui::merge) path: PathBuf,
    /// The path as the git hub knows it (canonical).
    pub(in crate::editor::ui::merge) key: PathBuf,
    /// Relative to the repository's working tree.
    pub(in crate::editor::ui::merge) relative: Option<String>,
    pub(in crate::editor::ui::merge) git: Entity<GitStore>,
    pub(in crate::editor::ui::merge) state: State,
    /// The result differs from how the tool opened it.
    pub(in crate::editor::ui::merge) modified: bool,
    /// The file was seen conflicted: when it stops being so, the tab closes.
    pub(in crate::editor::ui::merge) was_conflicted: bool,
    /// Apply or Accept is running: the watcher leaves the tab alone meanwhile.
    pub(in crate::editor::ui::merge) finishing: bool,
    pub(in crate::editor::ui::merge) focus_handle: FocusHandle,
    pub(in crate::editor::ui::merge) _subscriptions: Vec<Subscription>,
}
