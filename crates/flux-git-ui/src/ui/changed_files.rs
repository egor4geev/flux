//! The list of files a commit, a comparison or a stash changes: rows with a folder, the lines added and removed and the
//! letter of the status (`rows::file`), flat or under their folders (`settings::group_changed_files`, one choice for all
//! of them). The owner gives the files and the sides of their diffs and hears which one is chosen or opened; the line
//! counts come later and the rows don't wait for them.
//!
//! Keys (the context `CommitDetails`): ↑↓, ← → (folders), ↵ and ⌘D — the diff, F4 and ⌘↓ — the file itself; a right
//! click opens the menu.

/// The enums, one per file.
mod enums {
    pub(super) mod changed_files_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod changed_files;
    pub(super) mod menu;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod changed_files;
    mod menus;
    mod rows_view;
}

pub(crate) use enums::changed_files_event::ChangedFilesEvent;
pub(crate) use structs::changed_files::ChangedFiles;

use crate::model::commit::details::ListedFile;
use structs::menu::Menu;
