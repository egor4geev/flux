/// The enums, one per file.
mod enums {
    pub(super) mod tab_item;
}
/// The structs, one per file.
mod structs {
    pub(super) mod tab;
    pub(super) mod tab_menu;
}
/// The code: what a tab shows, the window's tabs and the tab menu.
mod implementations {
    mod tab_item;
    mod workspace;
}

pub(super) use enums::tab_item::TabItem;
pub(super) use structs::tab::Tab;
pub(super) use structs::tab_menu::TabMenu;
