//! Rename (shift-f6): a field with the symbol's name in a popover under the symbol; Enter asks the
//! language server to rename and applies its edit to every file.
//!
//! Open documents are edited through their editors (one undo step each); other files are edited
//! on disk (read, edit, atomic write — as `Document::save`), and the server is told they changed.

/// The enums, one per file.
mod enums {
    pub(super) mod state;
}
/// The structs, one per file.
mod structs {
    pub(super) mod rename_field;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod field_placement;
    pub(super) mod rename_field;
    pub(super) mod rename_keys;
    pub(super) mod workspace_edits;
}

pub use implementations::rename_keys::Confirm;
pub use implementations::rename_keys::Dismiss;
pub use implementations::rename_keys::init;
pub(crate) use implementations::rename_keys::open;
pub(crate) use implementations::workspace_edits::apply_to_file;
pub(crate) use implementations::workspace_edits::apply_workspace_edit;
pub(crate) use implementations::workspace_edits::difference;
pub(crate) use implementations::workspace_edits::document_edits;
pub use structs::rename_field::RenameField;

use enums::state::State;
use implementations::field_placement::{WIDTH, anchor_for};
