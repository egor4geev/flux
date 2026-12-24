use gpui::{Entity, FocusHandle, Subscription};

use crate::GitStore;
use crate::commit_panel::CommitPanel;
use crate::ui::commit::window::{Preview, PreviewKey};

pub struct CommitWindow {
    pub(in crate::ui::commit::window) git: Entity<GitStore>,
    pub(in crate::ui::commit::window) panel: Entity<CommitPanel>,
    pub(in crate::ui::commit::window) key: Option<PreviewKey>,
    pub(in crate::ui::commit::window) preview: Preview,
    pub(in crate::ui::commit::window) focus_handle: FocusHandle,
    /// The diff's events.
    pub(in crate::ui::commit::window) diff_events: Option<Subscription>,
    pub(in crate::ui::commit::window) _subscriptions: Vec<Subscription>,
}
