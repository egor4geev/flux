//! The editor's vocabulary for changes, undo, and movement through text.

/// The enums, one per file.
mod enums {
    pub(super) mod assoc;
    pub(super) mod char_class;
    pub(super) mod direction;
    pub(super) mod edit_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod revision;
    pub(super) mod text_change;
}

pub use enums::assoc::Assoc;
pub use enums::char_class::CharClass;
pub use enums::direction::Direction;
pub use enums::edit_kind::EditKind;
pub use structs::revision::Revision;
pub use structs::text_change::TextChange;
