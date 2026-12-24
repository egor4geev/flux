use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// The menu of a commit's action, open at `position`.
pub(in crate::ui::rebase) struct ActionMenu {
    pub(in crate::ui::rebase) menu: Entity<ContextMenu>,
    pub(in crate::ui::rebase) position: Point<Pixels>,
    pub(in crate::ui::rebase) _subscriptions: [Subscription; 2],
}
