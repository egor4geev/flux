//! MCP tool schemas, request parsing and result formatting.
//!
//! Tool output is for the model: English, plain text, paths relative to the project root, lines and
//! columns 1-based.

/// Enums, one per file.
mod enums {
    pub(super) mod query;
}
/// Structs, one per file.
mod structs {
    pub(super) mod problem;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod diagnostics;
    pub(super) mod dispatch;
    pub(super) mod edit_checks;
    pub(super) mod locations;
    pub(super) mod navigation;
    pub(super) mod open_files;
    mod problem;
    pub(super) mod symbols;
}

pub(in crate::agents) use enums::query::Query;
use implementations::diagnostics::origin;
pub(in crate::agents) use implementations::diagnostics::{
    diagnostics_text, document_problems, one_file, sort_problems,
};
pub use implementations::dispatch::specs;
pub(in crate::agents) use implementations::edit_checks::new_errors_note;
#[cfg(test)]
pub(in crate::agents) use implementations::locations::rope;
use implementations::locations::{MAX_CODE_CHARS, cut};
pub(in crate::agents) use implementations::locations::{
    line_col, normalized, requested_path, resolve_position, shown,
};
pub(in crate::agents) use implementations::navigation::{
    hover_text, places_heading, sorted_places, word_at, write_place,
};
pub(in crate::agents) use implementations::open_files::{open_request, write_open_file};
pub(in crate::agents) use implementations::symbols::{format_symbols, symbol_query};
pub(in crate::agents) use structs::problem::Problem;
