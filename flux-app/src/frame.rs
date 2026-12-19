//! The frame of a project window around the editor: the title bar, the launchpad, the start screen, the notifications
//! tool window, the settings overlay with its appearance pages, and the editor's context menu.

/// The action that sets the notification filter.
pub(crate) mod actions;
/// The data the window passes to the start screen.
pub(crate) mod api;
/// The items of the editor's context menu.
mod model {
    pub(crate) mod editor_menu;
}
/// The title bar, launchpad, start screen, notifications and settings.
mod ui {
    pub(crate) mod appearance_settings;
    pub(crate) mod launchpad;
    pub(crate) mod notifications_panel;
    pub(crate) mod settings_view;
    pub(crate) mod start_screen;
    pub(crate) mod title_bar;
}

pub(crate) use model::editor_menu;
pub(crate) use ui::{
    appearance_settings, launchpad, notifications_panel, settings_view, start_screen, title_bar,
};
