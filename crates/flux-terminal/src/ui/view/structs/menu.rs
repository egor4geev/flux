use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// The right-click menu and where it was opened.
pub(in crate::ui::view) struct Menu {
    pub(in crate::ui::view) menu: Entity<ContextMenu>,
    pub(in crate::ui::view) position: Point<Pixels>,
    pub(in crate::ui::view) _subscriptions: [Subscription; 2],
}
