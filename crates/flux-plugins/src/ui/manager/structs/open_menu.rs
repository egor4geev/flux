use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::ui::manager) struct OpenMenu {
    pub(in crate::ui::manager) menu: Entity<ContextMenu>,
    pub(in crate::ui::manager) position: Point<Pixels>,
    pub(in crate::ui::manager) _subscriptions: [Subscription; 2],
}
