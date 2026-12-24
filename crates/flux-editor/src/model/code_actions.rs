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
    pub(super) mod server_fix;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod best_fix;
    pub(super) mod group;
    pub(super) mod rows;
    pub(super) mod server_fix;
    pub(super) mod server_questions;
}

pub use enums::group::Group;
pub use enums::row_action::RowAction;
pub use implementations::best_fix::best_fix;
pub use implementations::rows::matches;
pub use implementations::rows::{is_divided, is_repeated, rows_of, sort_rows};
pub use implementations::server_questions::resolves_code_actions;
pub use implementations::server_questions::{offers_code_actions, overlapping, same_problem};
pub use structs::row::Row;
pub use structs::server_fix::ServerFix;
