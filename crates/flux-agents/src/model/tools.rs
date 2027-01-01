//! MCP tool schemas, request parsing and result formatting.
//!
//! Tool output is for the model: English, plain text, paths relative to the project root, lines and
//! columns 1-based.

/// Enums, one per file.
mod enums {
    pub(super) mod query;
}
/// Structures, one per file.
mod structs {
    pub(super) mod answer_page;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod answer_page;
    pub(super) mod board_specs;
    pub(super) mod debug_specs;
    pub(super) mod diagnostics;
    pub(super) mod dispatch;
    pub(super) mod edit_checks;
    pub(super) mod locations;
    pub(super) mod navigation;
    pub(super) mod open_files;
    pub(super) mod own_tools;
    pub(super) mod problem_line;
    pub(super) mod remote_photo;
    pub(super) mod run_specs;
    mod step_output;
    pub(super) mod subagent_tools;
    pub(super) mod symbols;
}

pub use enums::query::Query;
pub use flux_editor::diagnostics::{Problem, document_problems};
pub(crate) use implementations::board_specs::BOARD_NETWORK;
pub use implementations::board_specs::is_board_tool;
pub use implementations::debug_specs::{MAX_VALUE_DEPTH, is_debug_tool};
pub use implementations::diagnostics::{diagnostics_text, one_file, sort_problems};
pub use implementations::dispatch::specs;
pub use implementations::edit_checks::new_errors_note;
use implementations::locations::{MAX_CODE_CHARS, cut};
pub use implementations::locations::{
    line_col, normalized, requested_path, resolve_position, shown,
};
pub use implementations::navigation::{
    hover_text, places_heading, sorted_places, word_at, write_place,
};
pub use implementations::open_files::{open_request, write_open_file};
pub(crate) use implementations::own_tools::{is_own_tool, runs_in_window};
use implementations::problem_line::problem_line;
pub(crate) use implementations::remote_photo::NAME as REMOTE_PHOTO;
pub use implementations::run_specs::{
    MAX_ANSWER_BYTES, MAX_TEST_TIMEOUT_SECONDS, MAX_WAIT_SECONDS, TEST_TIMEOUT_SECONDS, is_run_tool,
};
pub(crate) use implementations::subagent_tools::{NAMES as SUBAGENT_NAMES, specs_for};
pub use implementations::subagent_tools::{
    agent_status, delegation, is_subagent_tool, messages, owns_child,
};
pub use implementations::symbols::{format_symbols, symbol_query};
pub use structs::answer_page::AnswerPage;
