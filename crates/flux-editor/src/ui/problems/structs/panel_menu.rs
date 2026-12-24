use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// The open menu of a row.
pub(in crate::ui::problems) struct PanelMenu {
    pub(in crate::ui::problems) menu: Entity<ContextMenu>,
    pub(in crate::ui::problems) position: Point<Pixels>,
    pub(in crate::ui::problems) _subscriptions: [Subscription; 2],
}
