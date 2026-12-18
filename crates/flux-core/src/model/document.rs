//! A document: text, selection, history, and the link to the file on disk.

/// The structs, one per file.
mod structs {
    pub(super) mod last_edit;
    pub(super) mod text_document;
}
/// The methods of the types above, one file per type.
mod implementations {
    mod text_document;
}

pub use crate::api::{EditKind, TextChange};
use structs::last_edit::LastEdit;
pub use structs::text_document::Document;
