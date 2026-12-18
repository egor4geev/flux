use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The right-click menu and where it was opened.
pub(in crate::terminal::ui::view) struct Menu {
    pub(in crate::terminal::ui::view) menu: Entity<ContextMenu>,
    pub(in crate::terminal::ui::view) position: Point<Pixels>,
    pub(in crate::terminal::ui::view) _subscriptions: [Subscription; 2],
}
