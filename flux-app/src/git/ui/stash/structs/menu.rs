use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// A popup menu of the tab.
pub(in crate::git::ui::stash) struct Menu {
    pub(in crate::git::ui::stash) menu: Entity<ContextMenu>,
    pub(in crate::git::ui::stash) position: Point<Pixels>,
    pub(in crate::git::ui::stash) _subscriptions: [Subscription; 2],
}
