use gpui::{Bounds, Entity, Pixels, Subscription};

use crate::base::context_menu::ContextMenu;

/// A picker's open menu.
pub(in crate::agents::ui::composer) struct OpenMenu {
    pub(in crate::agents::ui::composer) menu: Entity<ContextMenu>,
    pub(in crate::agents::ui::composer) anchor: Bounds<Pixels>,
    pub(in crate::agents::ui::composer) _subscriptions: [Subscription; 2],
}
