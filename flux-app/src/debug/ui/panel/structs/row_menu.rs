use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

/// The menu of a value.
pub(in crate::debug::ui::panel) struct RowMenu {
    pub(in crate::debug::ui::panel) menu: Entity<ContextMenu>,
    pub(in crate::debug::ui::panel) position: Point<Pixels>,
    pub(in crate::debug::ui::panel) _closed: [Subscription; 2],
}
