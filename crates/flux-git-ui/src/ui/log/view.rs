//! The log of the Git window (part B of stage 6.3), as JetBrains' Git tool window → Log: on the
//! left, the branches (HEAD, Local, Remote, Tags — a click filters the log by a branch, a double
//! click checks it out); in the middle, the filter bar (repository, branch, user, date, paths, text
//! or hash) and the commits with the graph, branch and tag labels, the author and the date; on the
//! right, the commit pane (`commit_details`).
//!
//! The same view shows a file's history or the history of a range of its lines
//! ([`LogScope::File`], [`LogScope::Lines`]): no graph and no branches, and ↵ (⌘D, a double click)
//! opens the diff of the file in the selected commit.
//!
//! Commits are read page by page in the background (`flux_git::log`), the next page when the list
//! is scrolled near its end; the log is read again when the repository's refs change (a commit, a
//! checkout, a fetch), keeping the selection.
//!
//! Motion (`flux_base::motion`): a reading after a change of refs, a Refresh or another filter keeps the
//! rows on screen until the new ones come (no "Reading…" in between); then the selection and the
//! cursor stay on their commits (the scroll too, unless the filter changed) and only the commits
//! that are new unfold. A selected row's color fades as focus leaves the list and comes back (a
//! selection moved with the keys shows at once); the sections of the branches pane turn their
//! chevrons and unfold their rows; the filter chips give under the mouse.
//!
//! Keys: ↑↓ (⇧ — extend), PageUp / PageDown, Home / End, ⌘A, ⌘C (copy hashes), ⌘F (search), ↵ / ⌘D
//! (a history's diff), the context menu of commits (`log_actions`).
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
    pub(super) mod commit_rows;
    mod filter_bar;
    mod filters;
    pub(super) mod git_log_view;
    pub(super) mod log_keys;
    mod menus;
    mod reading;
    pub(super) mod ref_labels;
    mod rows_view;
    mod selection;
}

pub use enums::filter_kind::FilterKind;
pub(crate) use implementations::commit_rows::selected_bg;
pub use implementations::log_keys::CopyHash;
pub use implementations::log_keys::ExtendNext;
pub use implementations::log_keys::ExtendPrevious;
pub use implementations::log_keys::FocusSearch;
pub use implementations::log_keys::OpenDiff;
pub use implementations::log_keys::PageDown;
pub use implementations::log_keys::PageUp;
pub use implementations::log_keys::Refresh;
pub use implementations::log_keys::ResetFilters;
pub use implementations::log_keys::SelectAll;
pub use implementations::log_keys::SelectFirst;
pub use implementations::log_keys::SelectLast;
pub use implementations::log_keys::SelectNext;
pub use implementations::log_keys::SelectPrevious;
pub use implementations::log_keys::ToggleBranches;
pub use implementations::log_keys::init;
pub use structs::git_log_view::GitLogView;

use enums::filter_menu::FilterMenu;
use implementations::commit_rows::summary_font;
use implementations::ref_labels::{label_style, render_label};
use structs::editing::Editing;
use structs::menu::Menu;
use structs::stale::Stale;

pub use crate::actions::SetRepo;
