//! Comparing branches, as JetBrains IDEs do: Compare with Current — the commits that are in the
//! chosen branch and not in the current one and the other way round (with the files of the selected
//! commit), and the files that differ between their tips; Show Diff with Working Tree — the files
//! that differ between a branch and the working tree. A double click (or ↵) on a file opens a
//! comparison diff tab (`git::OpenCompareDiff`); the dialog closes for it.
//!
//! Keys: ↑↓ along a list, → / ← between the commits and the selected commit's files, ⇥ between
//! Commits and Files, ↵ the diff, Esc closes.

/// The enums, one per file.
mod enums {
    pub(super) mod commit_row;
    pub(super) mod loading;
    pub(super) mod tab;
}
/// The structs, one per file.
mod structs {
    pub(super) mod compare_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod compare_dialog;
    pub(super) mod compare_keys;
    pub(super) mod compare_rows;
    pub(super) mod compared_changes;
    pub(super) mod diff_sides;
}

pub use implementations::compare_keys::Dismiss;
pub use implementations::compare_keys::FocusCommits;
pub use implementations::compare_keys::FocusFiles;
pub use implementations::compare_keys::OpenDiff;
pub use implementations::compare_keys::SelectNext;
pub use implementations::compare_keys::SelectPrevious;
pub use implementations::compare_keys::SwitchTab;
pub use implementations::compare_keys::init;
pub use implementations::compare_keys::workspace_actions;
pub use structs::compare_dialog::CompareDialog;

use enums::commit_row::CommitRow;
use enums::loading::Loading;
use enums::tab::Tab;
use implementations::compare_rows::{commit_row, commit_rows, file_row, section_row, step_within};
use implementations::compared_changes::{Changed, left_path};
use implementations::diff_sides::{commit_sides, files_sides};
