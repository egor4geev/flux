use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The filter menu and its subscriptions.
pub(in crate::frame::ui::notifications_panel) struct Menu {
    pub(in crate::frame::ui::notifications_panel) menu: Entity<ContextMenu>,
    pub(in crate::frame::ui::notifications_panel) position: Point<Pixels>,
    pub(in crate::frame::ui::notifications_panel) _subscriptions: [Subscription; 2],
}
