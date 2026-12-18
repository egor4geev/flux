//! LSP snippets (`insertTextFormat: Snippet`) → plain text with tab stops.
//!
//! The grammar is VS Code's: `$1`, `${1}`, `${1:default}` (nested), `${1|one,two|}`, `$0`,
//! variables `$NAME`, `${NAME}`, `${NAME:default}`, and transforms `${1/regex/format/flags}`.
//! Variables have no values here (there is no selection or clipboard to take them from): they
//! become their default text or nothing. Transforms are dropped. Anything that doesn't parse is
//! kept as literal text.

/// The structs, one per file.
mod structs {
    pub(super) mod parser;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod parser;
    pub(super) mod parsing;
}

pub use crate::api::Snippet;
pub use implementations::parsing::parse;
use structs::parser::Parser;
