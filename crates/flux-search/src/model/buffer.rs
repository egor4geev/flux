//! Search and replace in a document. Positions are `char` indices, as everywhere in flux.
//!
//! The functions are designed to run on a background thread: a snapshot of the rope (a clone is
//! O(1)) is gathered into a single `String`, because the matcher needs a contiguous byte slice.
//! This costs O(n) memory and time per search; it is noticeable for files of tens of megabytes
//! (tech debt).

/// The structs, one per file.
mod structs {
    pub(super) mod char_counter;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod char_counter;
    pub(super) mod search_and_replace;
}

pub use crate::api::BufferMatches;
pub use implementations::search_and_replace::{
    MAX_BUFFER_MATCHES, find_all, replace_all, replacement_for,
};
pub(crate) use structs::char_counter::CharCounter;
