//! Finding things: the command palette and what it remembers, file search by name, project search and Quick Switch.

/// Events the workspace handles.
pub(crate) mod api;
/// The file finder's rows; project search queries, results and selection.
mod model {
    pub(super) mod file_finder;
    pub(super) mod project_search;
}
/// The command palette, file finder, project search and Quick Switch.
mod ui {
    pub(crate) mod command_palette;
    pub(crate) mod file_finder;
    pub(crate) mod project_search;
    pub(crate) mod quick_switch;
}
/// The command palette's usage history on disk, the recent files and background project searches.
mod services {
    pub(crate) mod command_usage;
    pub(super) mod project_search;
    pub(crate) mod recent_files;
}

pub(crate) use services::{command_usage, recent_files};
pub(crate) use ui::{command_palette, file_finder, quick_switch};

/// The project search window and its events at the original search path.
pub(crate) mod project_search {
    pub(crate) use super::ui::project_search::{ProjectSearch, ProjectSearchEvent, Toggle, init};
}
