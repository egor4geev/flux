//! The editor core: text, selections, transactions, history.
//!
//! Knows nothing about the UI. All positions are character (`char`) indices in the document.

/// The types callers use to describe edits, history, and cursor movement.
mod api;
/// The document, its selections and edit history, and operations on text.
mod model {
    pub mod document;
    pub mod edit;
    pub mod history;
    pub mod movement;
    pub mod selection;
    pub mod text;
    pub mod transaction;
}

pub use document::{Document, EditKind, TextChange};
pub use model::{document, edit, history, movement, selection, text, transaction};
pub use ropey::{Rope, RopeSlice};
pub use selection::{Range, Selection};
pub use transaction::{Assoc, ChangeSet, Transaction};
