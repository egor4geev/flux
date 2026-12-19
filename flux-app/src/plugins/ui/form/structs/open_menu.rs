use gpui::{Entity, Pixels, Subscription};

use crate::base::context_menu::ContextMenu;

/// A dropdown's open menu.
pub(in crate::plugins::ui::form) struct OpenMenu {
    pub(in crate::plugins::ui::form) menu: Entity<ContextMenu>,
    /// The dropdown's field: the keyboard goes back to it.
    pub(in crate::plugins::ui::form) field: usize,
    pub(in crate::plugins::ui::form) position: gpui::Point<Pixels>,
    pub(in crate::plugins::ui::form) _subscriptions: [Subscription; 2],
}
