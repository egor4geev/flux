use gpui::{Bounds, Entity, Pixels, Subscription};

use flux_base::context_menu::ContextMenu;

/// A picker's open menu.
pub(in crate::ui::composer) struct OpenMenu {
    pub(in crate::ui::composer) menu: Entity<ContextMenu>,
    pub(in crate::ui::composer) anchor: Bounds<Pixels>,
    pub(in crate::ui::composer) _subscriptions: [Subscription; 2],
}
