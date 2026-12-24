//! Comparing two branches in a big window: the commits that one side has and the other lacks, both
//! ways, with the chosen commit beside them, and the files that differ between the tips, with the
//! chosen file's diff. Either side is chosen from a menu; the right one may be the working copy —
//! then there are only files.
//!
//! What a commit's file opens is a tab of the editor area: the window closes for it.
//!
//! Keys: ↑↓ along a list, → and ↵ into what it shows, ← back, ⇥ between Commits and Files, F7 / ⇧F7
//! along the differences, Esc closes.

/// The enums, one per file.
mod enums {
    pub(super) mod commit_row;
    pub(super) mod loading;
    pub(super) mod tab;
}
/// The structs, one per file.
mod structs {
    pub(super) mod compare_dialog;
    pub(super) mod menu;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod commit_rows;
    pub(super) mod compare_dialog;
    pub(super) mod compare_keys;
    pub(super) mod compare_view;
    pub(super) mod diff_sides;
    pub(super) mod menus;
    pub(super) mod reading;
}

pub use implementations::compare_keys::Dismiss;
pub use implementations::compare_keys::FocusCommits;
pub use implementations::compare_keys::FocusFiles;
pub use implementations::compare_keys::OpenDiff;
pub use implementations::compare_keys::SelectNext;
pub use implementations::compare_keys::SelectPrevious;
pub use implementations::compare_keys::SwitchTab;
pub use implementations::compare_keys::init;
pub use structs::compare_dialog::CompareDialog;

use enums::commit_row::CommitRow;
use enums::loading::Loading;
use enums::tab::Tab;
use implementations::commit_rows::{commit_rows, step_commit};
use implementations::diff_sides::compared_files;
use structs::menu::Menu;
