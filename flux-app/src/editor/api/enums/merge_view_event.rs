//! The events of the merge tool (`editor::merge_view`), for the workspace.

use crate::editor::api::Location;

/// What the merge tool asks the workspace to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeViewEvent {
    /// The file is resolved (or the conflict is gone): the tab closes.
    Close,
    /// Jump to Source: the file at a location, in its own tab.
    OpenFile(Location),
}
