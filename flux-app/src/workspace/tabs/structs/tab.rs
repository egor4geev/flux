use gpui::Subscription;

use crate::workspace::TabArea;
use crate::workspace::tabs::TabItem;

/// A tab of the editor area.
pub(in crate::workspace) struct Tab {
    pub(in crate::workspace) item: TabItem,
    /// The area it stands in.
    pub(in crate::workspace) area: TabArea,
    /// Pinned: it stands first in its strip, and the commands that close several tabs leave it.
    pub(in crate::workspace) pinned: bool,
    /// The tab strip and the window title follow the item: an editor's changes, a terminal tab's
    /// events.
    pub(in crate::workspace) _subscriptions: Vec<Subscription>,
}
