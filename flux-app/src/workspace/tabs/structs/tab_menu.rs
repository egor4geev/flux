use gpui::{Entity, Pixels, Point, Subscription};

/// The context menu of an editor tab, at the click.
pub(in crate::workspace) struct TabMenu {
    pub(in crate::workspace) menu: Entity<crate::base::context_menu::ContextMenu>,
    pub(in crate::workspace) position: Point<Pixels>,
    pub(in crate::workspace::tabs) _subscriptions: [Subscription; 2],
}
