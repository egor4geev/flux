use crate::ui::context_menu::Item;

impl Item {
    /// What ↑/↓ stop at: an available entry, a submenu.
    pub(in crate::ui::context_menu) fn selectable(&self) -> bool {
        matches!(
            self,
            Item::Entry { enabled: true, .. } | Item::Submenu { .. }
        )
    }
}
