use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// A context menu open at a point.
pub(in crate::ui::log::view) struct Menu {
    pub(in crate::ui::log::view) menu: Entity<ContextMenu>,
    pub(in crate::ui::log::view) position: Point<Pixels>,
    pub(in crate::ui::log::view) _subscriptions: [Subscription; 2],
}
