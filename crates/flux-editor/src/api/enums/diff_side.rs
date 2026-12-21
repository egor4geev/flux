//! One side of a comparison in the diff viewer (`editor::diff_view`), as Git and the agents name it.

use std::sync::Arc;

/// One side of a comparison (Compare with Current, Show Diff with Working Tree, stash files): a
/// file at a revision, or the working copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffSide {
    /// `rev:path` of the repository: a commit, a branch, `stash@{0}^1`, an index stage (`:2`);
    /// `path` is relative to the working tree (another path than the file's after a rename);
    /// `label` is the caption ("main", "Stash · WIP on main").
    Revision {
        rev: String,
        path: String,
        label: String,
    },
    /// The file in the working tree: its editor, editable.
    WorkingCopy,
    /// A text kept elsewhere: the file before Claude changed it (`None` — the file didn't exist);
    /// `label` is the caption ("Before Claude").
    Text {
        label: String,
        text: Option<Arc<str>>,
    },
}
