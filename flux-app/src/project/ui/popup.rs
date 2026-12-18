//! The project popup (part 10.4): a click on the project in the title bar shows the recent projects
//! and Open… under it, as the project widget of JetBrains IDEs, instead of the system's folder panel.
//!
//! The rows: the current project (marked; it stays where it is), then up to [`MAX_OTHERS`] other
//! recent projects, most recent first — a tile with the project's initials in a color of its own,
//! the name, the path and the git branch; a project open in another Flux window is marked. ↵ or a
//! click opens a project as the start screen does ([`Workspace::open_project`]: the window that has
//! it comes forward, otherwise this window or a new one, as Settings → System says); ⌥↵ or ⌥-click
//! opens it in a new window; × or ⌫ forgets it ("Remove from Recent Projects" of JetBrains IDEs).
//! «Open…» below is ⌘O: the system's folder panel. The palette opens the popup too
//! (`workspace::RecentProjects`, no shortcut — JetBrains' macOS keymap has none).
//!
//! [`Workspace::open_project`]: crate::workspace::Workspace::open_project
//! [`MAX_OTHERS`]: implementations::project_selection::MAX_OTHERS

/// The structs, one per file.
mod structs {
    pub(super) mod project;
    pub(super) mod project_popup;
    pub(super) mod row;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod branch;
    pub(super) mod key_bindings;
    pub(super) mod path_length;
    mod project;
    pub(super) mod project_chip;
    pub(super) mod project_popup;
    pub(super) mod project_selection;
    pub(super) mod project_tiles;
}

pub(crate) use implementations::branch::branch_label;
pub(crate) use implementations::branch::head_branch;
pub(crate) use implementations::key_bindings::init;
pub(crate) use implementations::key_bindings::workspace_actions;
use implementations::key_bindings::{
    Confirm, ConfirmInNewWindow, Dismiss, Remove, SelectNext, SelectPrevious,
};
use implementations::path_length::path_budget;
pub(crate) use implementations::project_chip::open;
use implementations::project_chip::open_in_new_window;
pub(crate) use implementations::project_chip::project_chip;
use implementations::project_popup::WIDTH;
use implementations::project_selection::projects_of;
use implementations::project_tiles::TILE_SIZE;
pub(crate) use implementations::project_tiles::project_tile;
use implementations::project_tiles::tile;
use implementations::project_tiles::{hue, initials};
use structs::project::Project;
pub(crate) use structs::project_popup::ProjectPopup;
use structs::row::Row;
