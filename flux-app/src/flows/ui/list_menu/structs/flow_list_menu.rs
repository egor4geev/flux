use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The menu of the right button over a row of the list.
pub(in crate::flows::ui) struct ListMenu {
    pub(in crate::flows::ui) menu: Entity<ContextMenu>,
    pub(in crate::flows::ui) position: Point<Pixels>,
    pub(in crate::flows::ui::list_menu) _subscriptions: [Subscription; 2],
}
