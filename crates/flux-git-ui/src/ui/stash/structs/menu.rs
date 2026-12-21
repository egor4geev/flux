use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// A popup menu of the tab.
pub(in crate::ui::stash) struct Menu {
    pub(in crate::ui::stash) menu: Entity<ContextMenu>,
    pub(in crate::ui::stash) position: Point<Pixels>,
    pub(in crate::ui::stash) _subscriptions: [Subscription; 2],
}
