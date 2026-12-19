use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// A context menu open at a point.
pub(in crate::git::ui::log::view) struct Menu {
    pub(in crate::git::ui::log::view) menu: Entity<ContextMenu>,
    pub(in crate::git::ui::log::view) position: Point<Pixels>,
    pub(in crate::git::ui::log::view) _subscriptions: [Subscription; 2],
}
