//! Places the language server named — usages of a symbol, several definitions — as the rows of a
//! list (`ui::usages`): each is a line of code with its syntax colors and the symbol in it, under
//! the name of its file.

/// The enums, one per file.
mod enums {
    pub(super) mod entry;
    pub(super) mod list_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod location_row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod entries;
    pub(super) mod location_rows;
    pub(super) mod location_targets;
}

pub use enums::entry::Entry;
pub use enums::list_kind::ListKind;
pub(crate) use implementations::entries::in_files;
pub use implementations::entries::{count, entries};
pub(crate) use implementations::location_rows::display_path;
pub use implementations::location_rows::rows;
pub use implementations::location_targets::from_definition;
pub use implementations::location_targets::from_locations;
pub use structs::location_row::LocationRow;

pub use crate::api::NavTarget;
