use gpui::{Entity, FocusHandle, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The open menu of a message.
pub(in crate::plugins::ui::conversation::view) struct Menu {
    pub(in crate::plugins::ui::conversation::view) menu: Entity<ContextMenu>,
    pub(in crate::plugins::ui::conversation::view) position: Point<Pixels>,
    /// Where the keyboard goes back when the menu closes with it (Esc): the feed, or the field.
    pub(in crate::plugins::ui::conversation::view) return_focus: FocusHandle,
    pub(in crate::plugins::ui::conversation::view) _subscriptions: [Subscription; 2],
}
