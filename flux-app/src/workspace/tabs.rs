/// The enums, one per file.
mod enums {
    pub(super) mod tab_item;
    pub(super) mod tab_look;
}
/// The structs, one per file.
mod structs {
    pub(super) mod closable;
    pub(super) mod tab;
    pub(super) mod tab_menu;
}
/// The code: what a tab shows, the window's tabs and the tab menu.
mod implementations {
    mod file_menu;
    mod pins;
    mod strip_buttons;
    mod tab_item;
    mod tab_look;
    mod workspace;
}

pub(super) use enums::tab_item::TabItem;
pub(super) use enums::tab_look::TabLook;
pub(super) use structs::closable::Closable;
pub(super) use structs::tab::Tab;
pub(super) use structs::tab_menu::TabMenu;
