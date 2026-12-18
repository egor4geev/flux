use crate::base::ui::context_menu::Item;

/// The items of a submenu: [`ContextMenu::submenu`](crate::base::ui::context_menu::structs::context_menu::ContextMenu::submenu) fills it.
#[derive(Default)]
pub struct Submenu {
    pub(in crate::base::ui::context_menu) items: Vec<Item>,
}
