//! A list of places the language server named — usages of a symbol, several definitions — as a
//! `Picker`: each row is the line of code with the symbol highlighted, and its file and line.
//! Enter jumps there (and Back returns).

/// The enums, one per file.
mod enums {
    pub(super) mod list_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod location_list;
    pub(super) mod location_row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod location_list;
    pub(super) mod location_opening;
    pub(super) mod location_rows;
    pub(super) mod location_targets;
}

pub(crate) use enums::list_kind::ListKind;
pub(crate) use implementations::location_opening::open;
pub(crate) use implementations::location_rows::rows;
pub(crate) use implementations::location_targets::from_definition;
pub(crate) use implementations::location_targets::from_locations;
pub(crate) use structs::location_list::LocationList;
pub(crate) use structs::location_row::LocationRow;

pub(crate) use crate::editor::api::NavTarget;
