use gpui::{Entity, Pixels, Point, Subscription};

use crate::base::context_menu::ContextMenu;

pub(in crate::editor::ui::blame) struct GutterMenu {
    pub(in crate::editor::ui::blame) menu: Entity<ContextMenu>,
    pub(in crate::editor::ui::blame) position: Point<Pixels>,
    pub(in crate::editor::ui::blame) _subscriptions: [Subscription; 2],
}
