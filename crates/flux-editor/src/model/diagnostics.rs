//! Diagnostics of a document: kept in the editor and shifted by its edits until the server sends
//! fresh ones; drawn as wavy underlines and colored line numbers; F2 / Shift+F2 go to the next /
//! previous one (errors first, as in JetBrains). A document may have several servers (Python:
//! pyright and ruff): each publication replaces only its own server's diagnostics.
//!
//! Plugins publish problems too (part 8.2, a linter): they live in the same list under an owner of
//! their own ([`plugin_owner`]: the high bit, never a server's id), so they are drawn, counted and
//! visited by F2 as the servers' are, and a server's publication doesn't touch them.

/// The enums, one per file.
mod enums {
    pub(super) mod severity;
}
/// The structs, one per file.
mod structs {
    pub(super) mod diagnostic;
    pub(super) mod diagnostics_paint;
    pub(super) mod document_diagnostics;
    pub(super) mod problem;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod diagnostic;
    pub(super) mod diagnostics_paint;
    pub(super) mod document_diagnostics;
    pub(super) mod plugin_owners;
    pub(super) mod problem;
    pub(super) mod problem_keys;
    pub(super) mod problem_status;
    pub(super) mod server_diagnostics;
    pub(super) mod severity;
    pub(super) mod underline_painting;
}

pub use enums::severity::Severity;
pub use implementations::plugin_owners::is_plugin_owner;
pub use implementations::plugin_owners::plugin_owner;
pub use implementations::problem::document_problems;
pub use implementations::problem_keys::NextProblem;
pub use implementations::problem_keys::PreviousProblem;
pub use implementations::problem_keys::ToggleProblems;
pub use implementations::problem_keys::actions;
pub use implementations::problem_keys::init;
pub use implementations::problem_status::status_item;
pub use implementations::server_diagnostics::code_from_lsp;
pub use implementations::server_diagnostics::from_lsp;
pub use implementations::server_diagnostics::known_files;
pub use implementations::server_diagnostics::severity_from_lsp;
pub use implementations::underline_painting::prepaint;
pub use structs::diagnostic::Diagnostic;
pub use structs::diagnostics_paint::DiagnosticsPaint;
pub use structs::document_diagnostics::Diagnostics;

use implementations::underline_painting::UNDERLINE_THICKNESS;

pub use crate::api::KnownFile;

pub use structs::problem::Problem;
