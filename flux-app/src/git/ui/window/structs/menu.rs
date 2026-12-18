use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::git::ui::window) struct Menu {
    pub(in crate::git::ui::window) menu: Entity<ContextMenu>,
    pub(in crate::git::ui::window) position: Point<Pixels>,
    pub(in crate::git::ui::window) _subscriptions: [Subscription; 2],
}
