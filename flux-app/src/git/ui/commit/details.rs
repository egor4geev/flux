//! The commit pane of the Git window (part C of stage 6.3), as the one of JetBrains' log: on top the
//! selected commit's changed files as a tree by directory (or a flat list), below the message, the
//! hash (a click copies it), the author and the date, the committer when another, the parents (a
//! click shows one in the log) and the branches that contain the commit ("In 3 branches: …", read
//! after the rest). Several selected commits: the files of all of them, the messages one by one.
//!
//! A double click, ↵ or ⌘D on a file opens its diff with the parent (`git::OpenCompareDiff`); with
//! several commits — from before the oldest one that touched it to the newest; F4 opens the file.
//! Everything is read in the background; a newer selection drops the answers to an older one.
//!
//! Motion (`crate::base::motion`): a new selection keeps the commit shown on screen until its own details
//! are read, then they fade in ("Reading…", late and fading in, only when nothing is shown yet);
//! commits stepped through quickly follow without the fade. The directories the user opens and
//! closes turn their chevrons and unfold their rows (a new commit's tree just appears); a selected
//! row's color fades as focus leaves the pane and comes back.

/// The enums, one per file.
mod enums {
    pub(super) mod loaded;
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod changed_file;
    pub(super) mod commit_details_view;
    pub(super) mod node;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod commit_details;
    pub(super) mod commit_details_view;
    pub(super) mod dates;
    pub(super) mod details_keys;
    pub(super) mod file_tree;
}

pub(crate) use implementations::dates::format_time;
pub use implementations::details_keys::Collapse;
pub use implementations::details_keys::CollapseAll;
pub use implementations::details_keys::Expand;
pub use implementations::details_keys::ExpandAll;
pub use implementations::details_keys::JumpToSource;
pub use implementations::details_keys::SelectNext;
pub use implementations::details_keys::SelectPrevious;
pub use implementations::details_keys::ShowDiff;
pub use implementations::details_keys::ToggleTree;
pub use implementations::details_keys::init;
pub use structs::commit_details_view::CommitDetailsView;

use enums::loaded::Loaded;
use enums::row::Row;
use implementations::commit_details::{Details, EMPTY_TREE};
use implementations::file_tree::{children_rows, row_depth, tree_rows};
use structs::changed_file::ChangedFile;
use structs::node::Node;
