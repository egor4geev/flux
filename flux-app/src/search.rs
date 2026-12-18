//! Finding things: the command palette and what it remembers, file search by name, project search and Quick Switch.

/// Events the workspace handles.
pub(crate) mod api;
/// The command palette, file finder, project search and Quick Switch.
mod ui {
    pub(crate) mod command_palette;
    pub(crate) mod file_finder;
    pub(crate) mod project_search;
    pub(crate) mod quick_switch;
}
/// The command palette's usage history on disk.
mod services {
    pub(crate) mod command_usage;
}

pub(crate) use services::command_usage;
pub(crate) use ui::{command_palette, file_finder, project_search, quick_switch};
