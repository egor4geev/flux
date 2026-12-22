use gpui::{Entity, Subscription};

use crate::project::file_tree::FileTreePanel;

/// The file tree and the subscription to its events; recreated whenever the project root changes.
pub(in crate::workspace) struct TreePanel {
    pub(in crate::workspace) panel: Entity<FileTreePanel>,
    pub(in crate::workspace) _subscription: Subscription,
}
