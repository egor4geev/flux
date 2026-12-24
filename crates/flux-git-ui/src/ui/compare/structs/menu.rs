use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// The menu open in the window: of a side to choose, or of a commit.
pub(in crate::ui::compare) struct Menu {
    pub(in crate::ui::compare) menu: Entity<ContextMenu>,
    pub(in crate::ui::compare) position: Point<Pixels>,
    pub(in crate::ui::compare) _subscriptions: [Subscription; 2],
}
