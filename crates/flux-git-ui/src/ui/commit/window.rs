//! "Changes": the commit panel in a big window, with the diff of the chosen file beside it.
//!
//! The panel is the very one of the island (its choice, its message and its checkboxes are the same); while the window is
//! open the island keeps an empty place for it. The diff is the editor's [`DiffView`]: its hunks have the checkboxes of
//! the commit, and its right side is the file's editor — the one of its tab, otherwise one this window holds and saves
//! when it leaves the file. ↑↓ in the list change the file and its diff, F7 / ⇧F7 walk the differences from anywhere in the
//! window, ⌘↵ commits, Esc closes.
//!
//! [`DiffView`]: flux_editor::diff_view::DiffView

/// The enums, one per file.
mod enums {
    pub(super) mod preview;
}
/// The structs, one per file.
mod structs {
    pub(super) mod commit_window;
    pub(super) mod preview_key;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod commit_window;
    pub(super) mod commit_window_keys;
}

pub use implementations::commit_window_keys::init;
pub use structs::commit_window::CommitWindow;

use enums::preview::Preview;
use implementations::commit_window_keys::Close;
use structs::preview_key::PreviewKey;
