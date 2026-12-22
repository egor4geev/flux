use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// A tab's context menu: drawn at the click point.
pub(in crate::ui::panel) struct Menu {
    pub(in crate::ui::panel) menu: Entity<ContextMenu>,
    pub(in crate::ui::panel) position: Point<Pixels>,
    pub(in crate::ui::panel) _subscriptions: [Subscription; 2],
}
