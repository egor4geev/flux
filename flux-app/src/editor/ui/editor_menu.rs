//! Menu lifetime, focus and placement belong to the editor. The window supplies its commands.
mod structs {
    pub(super) mod menu_builder;
    pub(super) mod menu_state;
    pub(super) mod open_menu;
    pub(super) mod plugin_menu;
}
mod implementations {
    pub(super) mod interaction;
    pub(super) mod key_bindings;
    pub(super) mod plugin_menu;
}
use implementations::interaction::show_at_caret;
pub(crate) use implementations::interaction::{init, render, secondary_click};
pub(crate) use implementations::key_bindings::*;
use structs::menu_builder::MenuBuilder;
pub(crate) use structs::menu_state::MenuState;
use structs::open_menu::OpenMenu;
pub(crate) use structs::plugin_menu::PluginMenu;
