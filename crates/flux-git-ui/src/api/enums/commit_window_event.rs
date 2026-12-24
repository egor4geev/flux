use std::path::PathBuf;

use flux_editor::api::Location;

/// What the "Changes" window asks the workspace.
#[derive(Debug, Clone, PartialEq)]
pub enum CommitWindowEvent {
    /// The editor of a file for the right side of its diff: the answer is `CommitWindow::show_working`.
    Working(PathBuf),
    /// Open a file at a place (Jump to Source of the diff): the window gives way to it.
    OpenFile(Location),
}
