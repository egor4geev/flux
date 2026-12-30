use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The menu of the line of the list the keyboard is at.
pub(in crate::run::ui::panel) struct RowMenu {
    pub(in crate::run::ui::panel) menu: Entity<ContextMenu>,
    pub(in crate::run::ui::panel) position: Point<Pixels>,
    pub(in crate::run::ui::panel) _subscriptions: [Subscription; 2],
}
