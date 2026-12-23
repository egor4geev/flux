use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The open menu of the page.
pub(in crate::frame::ui::start_screen) struct PageMenu {
    pub menu: Entity<ContextMenu>,
    pub position: Point<Pixels>,
    /// The keyboard goes back to the field once it closes.
    pub from_field: bool,
    pub _subscriptions: [Subscription; 2],
}
