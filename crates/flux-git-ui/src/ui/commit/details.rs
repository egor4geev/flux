//! The details of the commits chosen in the log or in a comparison: the message, the branches and tags, the author, the
//! hash (with a button that copies it), the parents (a click shows one in the log), the branches that have the commit
//! ("In 3 branches", read after the rest), and the changed files (`changed_files`) with the lines they gained and lost,
//! read after them. Several chosen commits: the files of all of them and their subjects. Under the editor the files stand
//! first, in a big window the message does ([`CommitDetailsView::set_files_first`]).
//!
//! A double click, ↵ or ⌘D on a file opens its diff with the parent (`git::OpenCompareDiff`); with
//! several commits — from before the oldest one that touched it to the newest.
//! Everything is read in the background; a newer selection drops the answers to an older one.
//!
//! Motion (`flux_base::motion`): a new selection keeps the commit shown on screen until its own details
//! are read, then they fade in (a skeleton, late, only when nothing is shown yet);
//! commits stepped through quickly follow without the fade.

/// The structs, one per file.
mod structs {
    pub(super) mod commit_details_view;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod commit_details;
    pub(super) mod commit_details_view;
    pub(super) mod details_keys;
    mod info_view;
}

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
