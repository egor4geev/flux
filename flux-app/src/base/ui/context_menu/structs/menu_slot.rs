use gpui::{ElementId, Entity, Pixels, Point};

use crate::base::ui::context_menu::ContextMenu;

/// A menu and its click.
pub(in crate::base::ui::context_menu) type Shown = (Entity<ContextMenu>, Point<Pixels>);

/// The element of [`ContextMenu::slot`]: the open menu, and the one that left fading out.
pub(in crate::base::ui::context_menu) struct MenuSlot {
    pub(in crate::base::ui::context_menu) id: ElementId,
    pub(in crate::base::ui::context_menu) open: Option<Shown>,
}
