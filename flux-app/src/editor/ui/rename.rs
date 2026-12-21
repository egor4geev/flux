//! Rename (shift-f6): a field with the symbol's name in a popover under the symbol; Enter asks the
//! language server to rename and applies its edit to every file.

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
pub use implementations::rename_keys::prepare_target;
pub use implementations::workspace_edits::group_by_file;
pub use implementations::workspace_edits::summary;
pub use structs::rename_field::RenameField;

use enums::state::State;
use implementations::field_placement::{WIDTH, anchor_for};

pub(crate) use crate::editor::model::rename::difference;
