use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// The menu of the right button over a row of the list.
pub(in crate::ui) struct ListMenu {
    pub(in crate::ui) menu: Entity<ContextMenu>,
    pub(in crate::ui) position: Point<Pixels>,
    pub(in crate::ui::list_menu) _subscriptions: [Subscription; 2],
}
