use gpui::{Entity, Subscription};

use crate::git::commit_panel::CommitPanel;

/// The commit window and the subscription to its events; recreated with the git hub.
pub(in crate::workspace) struct CommitPanelHandle {
    pub(in crate::workspace) panel: Entity<CommitPanel>,
    pub(in crate::workspace) _subscription: Subscription,
}
