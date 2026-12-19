//! The document parse tree as a synchronous state machine with no threads.
//!
//! Lifecycle:
//! 1. [`Syntax::edit`] is called on every edit, on the UI thread: just `Tree::edit`, microseconds.
//!    The tree stays usable for highlighting while a parse is in progress.
//! 2. [`Syntax::parse_job`] takes a snapshot of the text and the tree ([`ParseJob`], `Send +
//!    'static`).
//! 3. [`ParseJob::run`] anywhere (usually on a background executor) or
//!    [`ParseJob::run_with_budget`] directly on the UI thread with a budget of ~1 ms.
//! 4. [`Syntax::finish`] installs the new tree, replaying onto it the edits made after the job
//!    started.
//!
//! At most one job runs at a time: edits made during a parse accumulate and go into the next parse,
//! so a long parse doesn't build up a queue.
//!
//! A language with an injections query (plugin API 0.4) embeds others: after the document's tree,
//! the job finds and parses the embedded documents ([`crate::model::injection`]) — within the same budget
//! on the UI thread, and whatever doesn't fit (or is a WebAssembly grammar) goes on in the
//! background like the document's own parse.

/// The enums, one per file.
mod enums {
    pub(super) mod pending_edit;
}
/// The structs, one per file.
mod structs {
    pub(super) mod document_tree;
    pub(super) mod in_flight;
    pub(super) mod injection;
    pub(super) mod parse_job;
    pub(super) mod parse_result;
}
/// Type implementations and related functions.
mod implementations {
    mod document_tree;
    mod in_flight;
    mod parse_job;
    pub(super) mod parser_creation;
    pub(super) mod tree_edits;
}

use enums::pending_edit::PendingEdit;
use implementations::parser_creation::new_parser;
use implementations::tree_edits::apply_edits;
pub use structs::document_tree::Syntax;
use structs::in_flight::InFlight;
pub use structs::injection::Injection;
pub use structs::parse_job::ParseJob;
pub use structs::parse_result::ParseResult;
