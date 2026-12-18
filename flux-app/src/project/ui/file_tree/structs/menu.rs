use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::project::ui::file_tree) struct Menu {
    pub(in crate::project::ui::file_tree) menu: Entity<ContextMenu>,
    /// The click point in window coordinates.
    pub(in crate::project::ui::file_tree) position: Point<Pixels>,
    pub(in crate::project::ui::file_tree) _subscriptions: [Subscription; 2],
}
