use gpui::{Entity, Pixels, Point, Subscription};

use flux_base::context_menu::ContextMenu;

/// The menu of a file.
pub(in crate::ui::changed_files) struct Menu {
    pub(in crate::ui::changed_files) menu: Entity<ContextMenu>,
    pub(in crate::ui::changed_files) position: Point<Pixels>,
    pub(in crate::ui::changed_files) _subscriptions: [Subscription; 2],
}
