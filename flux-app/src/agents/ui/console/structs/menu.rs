use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::agents::ui::console) struct Menu {
    pub(in crate::agents::ui::console) menu: Entity<ContextMenu>,
    pub(in crate::agents::ui::console) position: Point<Pixels>,
    pub(in crate::agents::ui::console) _subscriptions: [Subscription; 2],
}
