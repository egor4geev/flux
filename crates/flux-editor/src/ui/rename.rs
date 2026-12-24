//! Rename (shift-f6): a form at the symbol with its name and how many places it is in; Enter asks
//! the language server to rename and applies its edit to every file. The form doesn't wait for the
//! server: it opens at once with the word at the cursor.

/// The enums, one per file.
mod enums {
    pub(super) mod places;
    pub(super) mod state;
}
/// The structs, one per file.
mod structs {
    pub(super) mod rename_field;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod rename_field;
    pub(super) mod rename_keys;
    pub(super) mod workspace_edits;
}

pub use implementations::rename_keys::Confirm;
pub use implementations::rename_keys::Dismiss;
pub use implementations::rename_keys::init;
pub use implementations::rename_keys::prepare_target;
pub use implementations::workspace_edits::group_by_file;
pub use implementations::workspace_edits::summary;
pub use structs::rename_field::RenameField;

use enums::places::Places;
use enums::state::State;

pub use crate::model::rename::difference;
