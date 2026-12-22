//! Text changes.
//!
//! [`ChangeSet`] describes an edit of the whole document as a sequence of `Retain` / `Delete` /
//! `Insert` operations that covers it entirely. This representation is easy to apply, to invert
//! (for undo), and to use for remapping positions.

/// The enums, one per file.
mod enums {
    pub(super) mod operation;
}
/// The structs, one per file.
mod structs {
    pub(super) mod change_set;
    pub(super) mod text_edit;
}
/// The methods of the types above, one file per type.
mod implementations {
    mod change_set;
    mod text_edit;
}

pub use crate::api::Assoc;
pub use enums::operation::Operation;
pub use structs::change_set::{Change, ChangeSet};
pub use structs::text_edit::Transaction;
