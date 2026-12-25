//! The events of the merge tool (`editor::merge_view`), for the workspace.

use std::path::PathBuf;

use crate::api::Location;

/// What the merge tool asks the workspace to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeViewEvent {
    /// The window closes: the result was dropped, or the conflict is gone.
    Close,
    /// The merge tool finished resolving `path` in `repo`; `last` says whether no other conflicts
    /// remain in that repository, `note` is the line that says so in the list of the others.
    Resolved {
        repo: usize,
        path: PathBuf,
        last: bool,
        note: String,
    },
    /// Jump to Source: the file at a location, in its own tab.
    OpenFile(Location),
}
