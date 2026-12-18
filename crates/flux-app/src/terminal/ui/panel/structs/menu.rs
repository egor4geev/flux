use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// A tab's context menu: drawn at the click point.
pub(in crate::terminal::ui::panel) struct Menu {
    pub(in crate::terminal::ui::panel) menu: Entity<ContextMenu>,
    pub(in crate::terminal::ui::panel) position: Point<Pixels>,
    pub(in crate::terminal::ui::panel) _subscriptions: [Subscription; 2],
}
