//! What a row of «My automations» offers besides selecting it: the trash on the row under the mouse
//! and on the selected one, the menu of the right button (Turn On / Turn Off, Delete…) and ⌘⌫ for
//! the selected automation. Deleting asks first, in one calm question. The canvas menus of blocks
//! and groups (`groups.rs`) open in the same slot.

/// The structs, one per file.
mod structs {
    pub(super) mod flow_list_menu;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod flows_view;
}

pub(crate) use implementations::flows_view::*;
pub(in crate::flows::ui) use structs::flow_list_menu::ListMenu;
