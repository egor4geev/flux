//! Edit history for undo/redo.
//!
//! Edits are collected into groups: characters typed in a row are undone with a single Cmd+Z.

/// The structs, one per file.
mod structs {
    pub(super) mod edit_history;
    pub(super) mod group;
}
/// The methods of the types above, one file per type.
mod implementations {
    mod edit_history;
}

pub use crate::api::Revision;
pub use structs::edit_history::History;
use structs::group::Group;
