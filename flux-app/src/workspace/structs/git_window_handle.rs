use gpui::{Entity, Subscription};

use crate::git::window::GitWindow;

/// The Git window and the subscriptions to it.
pub(in crate::workspace) struct GitWindowHandle {
    pub(in crate::workspace) window: Entity<GitWindow>,
    pub(in crate::workspace) _subscriptions: [Subscription; 2],
}
