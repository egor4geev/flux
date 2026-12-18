use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// A popup menu of the window: the context menu or the message history.
pub(in crate::git::ui::commit::panel) struct Menu {
    pub(in crate::git::ui::commit::panel) menu: Entity<ContextMenu>,
    pub(in crate::git::ui::commit::panel) position: Point<Pixels>,
    pub(in crate::git::ui::commit::panel) _subscriptions: [Subscription; 2],
}
