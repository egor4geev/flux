//! The events of the diff viewer (`editor::diff_view`), for the workspace.

use crate::api::Location;

/// What the diff viewer asks the workspace to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffViewEvent {
    /// Jump to Source (F4, ⌘↓): the file at a location, in its own tab.
    OpenFile(Location),
    /// The whole file goes back to HEAD, after a question.
    RollBack,
    /// The view is done (an answered Claude proposal): its tab closes.
    Close,
}
