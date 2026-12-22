//! Requests from the project search window.

use std::path::PathBuf;

use crate::workspace::Location;

/// What the window asks of the Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectSearchEvent {
    /// Open the file and select the match; `focus` moves focus to the editor.
    Open { location: Location, focus: bool },
    /// Open a file found by its name (as ⌘P does: an open file keeps its cursor) and focus it.
    OpenFile(PathBuf),
    /// Return focus to the editor (Esc, the window has closed).
    FocusEditor,
}
