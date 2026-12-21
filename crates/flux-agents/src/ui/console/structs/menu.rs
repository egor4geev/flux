use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

pub(in crate::ui::console) struct Menu {
    pub(in crate::ui::console) menu: Entity<ContextMenu>,
    pub(in crate::ui::console) position: Point<Pixels>,
    pub(in crate::ui::console) _subscriptions: [Subscription; 2],
}
