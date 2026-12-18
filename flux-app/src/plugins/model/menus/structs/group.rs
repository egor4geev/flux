use crate::plugins::model::menus::Item;

/// One plugin's items in a menu.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::plugins::model::menus) struct Group {
    /// The plugin's name in the interface language: the title of its submenu.
    pub(in crate::plugins::model::menus) name: String,
    pub(in crate::plugins::model::menus) items: Vec<Item>,
}
