//! The log of a repository: the tree of branches (a click filters by a branch, a double click checks it out), the filter
//! bar (text or hash, branch, author, date, paths) over the commits with their graph, and the details of the chosen ones
//! (`commit_details`). What fits depends on the width the view gets (`LogColumns`): the same view stands under the
//! editor, in the big window and in an editor tab.
//!
//! The same view shows a file's history or the history of a range of its lines
//! ([`LogScope::File`], [`LogScope::Lines`]): two-line rows, and beside them the diff of the file in the chosen commit
//! (`diff_pane`).
//!
//! Commits are read page by page in the background (`flux_git::log`), the next page when the list
//! is scrolled near its end; the graph and the muted rows go on from the page before. The log is read again when the
//! repository's refs change (a commit, a checkout, a fetch), keeping the selection.
//!
//! Motion (`flux_base::motion`): a reading after a change of refs, a Refresh or another filter keeps the
//! rows on screen until the new ones come (no "Reading…" in between); then the selection and the
//! cursor stay on their commits (the scroll too, unless the filter changed) and only the commits
//! that are new unfold. The sections of the tree turn their chevrons and unfold their rows; the filters give under the
//! mouse.
//!
//! Keys: ↑↓ (⇧ — extend), ← (the parent), PageUp / PageDown, Home / End, ⌘A, ⌘C (copy hashes), ⌘F (search; ↓ and ↵ go
//! back to the list, ⎋ clears it), ↵ / ⌘D (the diff), the context menu of commits (`log_actions`).
//!
//! [`LogScope::File`]: crate::model::log::view::LogScope::File
//! [`LogScope::Lines`]: crate::model::log::view::LogScope::Lines

/// The enums, one per file.
mod enums {
    pub(super) mod filter_kind;
    pub(super) mod filter_menu;
}
/// The structs, one per file.
mod structs {
    pub(super) mod editing;
    pub(super) mod git_log_view;
    pub(super) mod menu;
    pub(super) mod stale;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod branches_pane;
    mod filter_bar;
    mod filters;
    pub(super) mod git_log_view;
    mod history_view;
    pub(super) mod log_keys;
    mod menus;
    mod reading;
    mod rows_view;
    mod selection;
}

pub use enums::filter_kind::FilterKind;
pub use implementations::log_keys::ClearSearch;
pub use implementations::log_keys::CopyHash;
pub use implementations::log_keys::ExtendNext;
pub use implementations::log_keys::ExtendPrevious;
pub use implementations::log_keys::FocusSearch;
pub use implementations::log_keys::LeaveSearch;
pub use implementations::log_keys::OpenDiff;
pub use implementations::log_keys::PageDown;
pub use implementations::log_keys::PageUp;
pub use implementations::log_keys::Refresh;
pub use implementations::log_keys::ResetFilters;
pub use implementations::log_keys::SelectAll;
pub use implementations::log_keys::SelectFirst;
pub use implementations::log_keys::SelectLast;
pub use implementations::log_keys::SelectNext;
pub use implementations::log_keys::SelectParent;
pub use implementations::log_keys::SelectPrevious;
pub use implementations::log_keys::ToggleBranches;
pub use implementations::log_keys::init;
pub use structs::git_log_view::GitLogView;

use enums::filter_menu::FilterMenu;
use structs::editing::Editing;
use structs::menu::Menu;
use structs::stale::Stale;

pub use crate::actions::SetRepo;
