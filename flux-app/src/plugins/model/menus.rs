//! The plugins' items in the context menus (part 8.2): the editor's, the project tree's and a
//! tab's, from the manifests' `[[menus]]`. Under the menu's own items, after a separator, come the
//! commands of the running plugins that fit what the menu is opened on (`when`: a selection, a
//! file, a folder) and that the plugin hasn't grayed out — the plugins by name, a plugin's single
//! item as it is, several in a submenu named after the plugin (as Claude ›, Git ›). A command run
//! from a menu gets its context ([`CommandOrigin`]): the menu's source and the files it was
//! opened on.
//!
//! [`CommandOrigin`]: crate::plugins::CommandOrigin

/// The structs, one per file.
mod structs {
    pub(super) mod group;
    pub(super) mod item;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod context_menu;
}

pub(crate) use crate::plugins::api::MenuTarget;
pub(crate) use implementations::context_menu::{append, register_editor};
use structs::group::Group;
use structs::item::Item;
