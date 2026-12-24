use gpui::{Entity, FocusHandle, Subscription};

use crate::GitStore;
use crate::commit_panel::CommitPanel;
use crate::ui::commit::window::{Preview, PreviewKey};
use crate::ui::diff_pane::DiffPane;

pub struct CommitWindow {
    pub(in crate::ui::commit::window) git: Entity<GitStore>,
    pub(in crate::ui::commit::window) panel: Entity<CommitPanel>,
    pub(in crate::ui::commit::window) key: Option<PreviewKey>,
    pub(in crate::ui::commit::window) preview: Preview,
    /// The Stash tab is shown: the right half is the diff of the stash's chosen file.
    pub(in crate::ui::commit::window) on_stash: bool,
    pub(in crate::ui::commit::window) stash: Entity<DiffPane>,
    pub(in crate::ui::commit::window) focus_handle: FocusHandle,
    /// The diff's events.
    pub(in crate::ui::commit::window) diff_events: Option<Subscription>,
    pub(in crate::ui::commit::window) _subscriptions: Vec<Subscription>,
}
