use crate::model::menus::Item;

/// One plugin's items in a menu.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::menus) struct Group {
    /// The plugin's name in the interface language: the title of its submenu.
    pub(in crate::model::menus) name: String,
    pub(in crate::model::menus) items: Vec<Item>,
}
