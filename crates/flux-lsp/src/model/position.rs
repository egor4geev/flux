//! Character indices in a rope ↔ LSP positions (line + UTF-16 code unit offset), and file paths ↔
//! `file://` URIs.
//!
//! Lines are counted the LSP way: only `\n`, `\r\n`, and a lone `\r` end a line. The rope also
//! breaks lines at VT, FF, NEL, LS, and PS (U+000B, U+000C, U+0085, U+2028, U+2029); for a language
//! server these are ordinary characters, so in a document that contains them rope line numbers
//! would drift from the server's, and incremental sync would corrupt the server's copy. [`Lines`]
//! finds these characters once (a byte scan that normally finds none) and corrects rope line
//! numbers by them; without them, a conversion is plain rope arithmetic, O(log n).
//!
//! A position between the `\r` and `\n` of a CRLF can't be expressed in LSP terms; [`to_lsp`] gives
//! the end of the line there, past the `\r`, which servers clamp to the end of the line.

/// The structs, one per file.
mod structs {
    pub(super) mod lines;
    #[cfg(test)]
    pub(crate) mod random_generator;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod conversions;
    pub(super) mod file_uris;
    pub(super) mod line_breaks;
    mod lines;
    #[cfg(test)]
    mod random_generator;
}

pub use implementations::conversions::from_lsp;
pub use implementations::conversions::range_from_lsp;
pub use implementations::conversions::range_to_lsp;
pub use implementations::conversions::to_lsp;
pub use implementations::file_uris::path_from_uri;
pub use implementations::file_uris::path_text;
pub use implementations::file_uris::uri_from_path;
pub use implementations::file_uris::uri_text;
use implementations::line_breaks::extra_breaks;
pub use structs::lines::Lines;
#[cfg(test)]
pub(crate) use structs::random_generator as tests;
#[cfg(test)]
use tests::Rng;
