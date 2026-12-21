//! The rows of the ⌥↵ popup as data: their groups by the code action's kind, their order (quick
//! fixes of the problems first, then refactorings and source actions, Claude at the bottom), speed
//! search, the line between groups; which servers offer and resolve actions and the problems a
//! request carries.

/// The enums, one per file.
mod enums {
    pub(super) mod group;
    pub(super) mod row_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod group;
    pub(super) mod rows;
    pub(super) mod server_questions;
}

pub(crate) use enums::group::Group;
pub(in crate::editor) use enums::row_action::RowAction;
pub(crate) use implementations::rows::matches;
pub(in crate::editor) use implementations::rows::{is_divided, rows_of, sort_rows};
pub use implementations::server_questions::resolves_code_actions;
pub(in crate::editor) use implementations::server_questions::{
    offers_code_actions, overlapping, same_problem,
};
pub(in crate::editor) use structs::row::Row;
