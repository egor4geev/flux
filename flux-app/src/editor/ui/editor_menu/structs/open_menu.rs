use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::editor::ui::editor_menu) struct OpenMenu {
    pub(in crate::editor::ui::editor_menu) menu: Entity<ContextMenu>,
    /// Window coordinates.
    pub(in crate::editor::ui::editor_menu) position: Point<Pixels>,
    pub(in crate::editor::ui::editor_menu) _subscriptions: [Subscription; 2],
}
