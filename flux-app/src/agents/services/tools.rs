//! Flux's tools for Claude (part 9.2, wiki ADR-030): the `flux` MCP server of every session
//! ([`crate::agents::session`]) offers them, the window runs them. What the IDE knows and the
//! terminal CLI doesn't: the problems the language servers find, definitions, usages, types and
//! symbols from the servers already running, the files open in the editor; and a file to show the
//! user. They only read (and open a tab), so they run without a permission card.
//!
//! After an edit of Claude, [`after_edit`] waits briefly for the file's language server and tells
//! Claude the new errors (Settings → Claude Code → "Tell Claude about new problems…"), as the IDE
//! integrations of Claude Code do.
//!
//! A file nobody has open is opened on its servers in the background (`LspStore::open_background`)
//! for as long as it is among the last few used; the answer waits for the server a few seconds.
//! `open_file` shows the file in a tab but leaves the keyboard where it was (the chat's field); when
//! a chat is the active editor tab, the file's tab opens behind it, so the chat stays in sight.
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

use enums::query::Query;
use implementations::diagnostics::editor_problems;
use implementations::diagnostics::get_diagnostics;
use implementations::diagnostics::origin;
pub use implementations::dispatch::call;
pub use implementations::dispatch::specs;
pub use implementations::edit_checks::after_edit;
pub use implementations::edit_checks::count_errors_in_files;
#[cfg(test)]
use implementations::edit_checks::new_errors_note;
use implementations::locations::MAX_CODE_CHARS;
use implementations::locations::cut;
use implementations::locations::editor_for;
use implementations::locations::file_server;
use implementations::locations::line_col;
use implementations::locations::normalized;
use implementations::locations::open_texts;
use implementations::locations::resolve_path;
use implementations::locations::resolve_position;
use implementations::locations::server_problem;
use implementations::locations::shown;
use implementations::locations::wait;
#[cfg(test)]
use implementations::navigation::format_places;
use implementations::navigation::navigate;
use implementations::open_files::get_open_files;
use implementations::open_files::open_file;
use implementations::symbols::search_symbols;
use structs::problem::Problem;
