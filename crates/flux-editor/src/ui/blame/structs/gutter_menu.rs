use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

pub(in crate::ui::blame) struct GutterMenu {
    pub(in crate::ui::blame) menu: Entity<ContextMenu>,
    pub(in crate::ui::blame) position: Point<Pixels>,
    pub(in crate::ui::blame) _subscriptions: [Subscription; 2],
}
