//! The rope as tree-sitter sees it: byte chunks without copying the text, and counting of line
//! breaks and characters.

/// The structs, one per file.
mod structs {
    pub(super) mod byte_chunks;
    pub(super) mod char_counter;
}
/// Type implementations and related functions.
mod implementations {
    mod byte_chunks;
    mod char_counter;
    pub(super) mod character_count;
    pub(super) mod line_breaks;
    pub(super) mod rope_chunks;
}

use implementations::character_count::count_char_starts;
pub(crate) use implementations::line_breaks::count_byte;
pub(crate) use implementations::line_breaks::count_newlines;
pub(crate) use implementations::rope_chunks::byte_chunks;
pub(crate) use implementations::rope_chunks::chunk_from;
#[cfg(test)]
use implementations::rope_chunks::tests::chunky_rope;
pub(crate) use structs::byte_chunks::ByteChunks;
pub(crate) use structs::char_counter::CharCounter;
