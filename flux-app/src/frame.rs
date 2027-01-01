//! The frame of a project window around the editor: the title bar, the launchpad, the start screen, the notifications
//! tool window, the settings overlay with its appearance pages, and the editor's context menu.

/// The action that sets the notification filter.
pub(crate) mod actions;
/// The data the window passes to the start screen.
pub(crate) mod api;
/// The items of the editor's context menu, settings sections and language server labels and operations.
mod model {
    pub(crate) mod editor_menu;
    pub(crate) mod membership;
    pub(crate) mod settings_view;
}
/// The title bar, launchpad, start screen, notifications and settings.
mod ui {
    pub(crate) mod appearance_settings;
    pub(crate) mod launchpad;
    pub(crate) mod membership;
    pub(crate) mod notifications_panel;
    pub(crate) mod settings_look;
    pub(crate) mod settings_view;
    pub(crate) mod start_screen;
    pub(crate) mod telemetry_json;
    pub(crate) mod title_bar;
}

/// Language server checks, installation and the settings environment.
mod services {
    pub(crate) mod settings_view;
}

pub(crate) use model::editor_menu;
pub(crate) use ui::{
    appearance_settings, launchpad, notifications_panel, start_screen, telemetry_json, title_bar,
};

/// The details of the pages about the look that the first run shows too.
pub(crate) mod settings_look {
    pub(crate) use super::ui::settings_look::{
        SchemeCards, appearance_params, interface_params, landscape_param, opening_params,
        small_scene_cards,
    };
}

/// The status in Flux: its block in Settings, its sign and name for the status bar.
pub(crate) mod membership {
    pub(crate) use super::model::membership::role_name;
    pub(crate) use super::ui::membership::{PLACE, role_sign};
}

/// Settings sections, overlay, actions and key bindings.
pub(crate) mod settings_view {
    pub(crate) use super::model::settings_view::Section;
    #[cfg(feature = "scenario")]
    pub(crate) use super::ui::settings_view::invented_state;
    pub(crate) use super::ui::settings_view::{
        About, SettingsView, Toggle, in_order, init, is_open, language_param, open, open_at,
        open_plugin, toggle,
    };
}
