use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::plugins::ui::manager) struct OpenMenu {
    pub(in crate::plugins::ui::manager) menu: Entity<ContextMenu>,
    pub(in crate::plugins::ui::manager) position: Point<Pixels>,
    pub(in crate::plugins::ui::manager) _subscriptions: [Subscription; 2],
}
