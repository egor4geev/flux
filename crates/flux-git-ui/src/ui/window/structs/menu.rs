use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

pub(in crate::ui::window) struct Menu {
    pub(in crate::ui::window) menu: Entity<ContextMenu>,
    pub(in crate::ui::window) position: Point<Pixels>,
    pub(in crate::ui::window) _subscriptions: [Subscription; 2],
}
