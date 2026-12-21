//! Jump history, document requests, cursor matching and formatting edits.

/// The structs, one per file.
mod structs {
    pub(super) mod nav_state;
    pub(super) mod place;
    pub(super) mod request;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod definitions_and_usages;
    pub(super) mod jumps;
    pub(super) mod nav_state;
    pub(super) mod reformatting;
    pub(super) mod request;
    pub(super) mod server_requests;
}

pub(crate) use implementations::definitions_and_usages::is_at_cursor;
pub(crate) use implementations::jumps::current_place;
pub(crate) use implementations::reformatting::{apply_formatting, server_edits, supported};
pub(crate) use implementations::server_requests::{
    classify_error, error_message, symbol_at, word_at,
};
pub use structs::nav_state::NavState;
pub(crate) use structs::place::Place;
pub(crate) use structs::request::Request;

use implementations::jumps::HISTORY_LIMIT;
