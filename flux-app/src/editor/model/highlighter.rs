//! Highlighting of the editor's document: the parse tree, its parsing in the background, and the
//! mapping of captures to theme scopes.
//!
//! The parse cycle ([`parse`]):
//! - after an edit — first synchronously, with the budget [`SYNC_PARSE_BUDGET`]: it usually
//!   finishes in time, and the frame is drawn right away with fresh highlighting;
//! - if it didn't finish in time, or this is a file open, a language change, or a re-parse — the
//!   parse goes to the background executor; when it completes: `finish`, a re-parse if there were
//!   edits in the meantime, and a redraw;
//! - until the parse is ready, highlighting is taken from the old tree shifted by the edits
//!   (`Syntax::edit`), so there is no flicker.
//!
//! A plugin's WebAssembly grammar (stage 8.3) is never parsed on the UI thread, and each of its
//! parses runs on a thread of its own instead of the background executor: its scanner is a plugin's
//! code that may never return, and then flux-syntax's watchdog marks the grammar failed and only
//! that thread is stuck.
//!
//! Trees cost memory — about 28 bytes per byte of the file (release 0.9.0: 40 tabs held 132 MB) —
//! so only tabs that were on screen have one ([`in_sight`]): a tab restored out of sight is parsed
//! when first shown, and a tab out of sight for [`RELEASE_AFTER`] that isn't among the
//! [`KEEP_RECENT`] drawn last lets its tree go (a sweep, [`ensure_sweep`]). The colors of the lines
//! around the ones last on screen are kept then, and drawn until the new parse is in: a tab shown
//! again doesn't flash plain text.
//!
//! The highlight query is compiled in the background (`ParseJob::run`), so [`HighlightMap`] is
//! built only after a background parse, via `try_new` — one for the document's language and one
//! for each language embedded in it (injections, plugin API 0.4). A language that embeds others
//! is parsed off the UI thread on a thread of its own, like a WebAssembly grammar: the embedded
//! languages are plugins' grammars.
//!
//! [`SYNC_PARSE_BUDGET`]: crate::editor::model::highlighter::implementations::parsing::SYNC_PARSE_BUDGET
//! [`RELEASE_AFTER`]: crate::editor::model::highlighter::implementations::tree_release::RELEASE_AFTER
//! [`KEEP_RECENT`]: crate::editor::model::highlighter::implementations::tree_release::KEEP_RECENT
//! [`HighlightMap`]: flux_syntax::HighlightMap

/// The enums, one per file.
mod enums {
    pub(super) mod parse_mode;
}
/// The structs, one per file.
mod structs {
    pub(super) mod document_highlighter;
    pub(super) mod editors_provider;
    pub(super) mod kept_lines;
    pub(super) mod tree_sweep;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod document_highlighter;
    mod editors_provider;
    pub(super) mod parsing;
    pub(super) mod tree_release;
    pub(super) mod tree_sweep;
}

pub use enums::parse_mode::ParseMode;
pub use implementations::parsing::MAX_HIGHLIGHT_BYTES;
pub use implementations::parsing::in_sight;
pub use implementations::parsing::parse;
pub use implementations::tree_release::set_editors_provider;
pub use structs::document_highlighter::Highlighter;

use implementations::tree_release::ensure_sweep;
use structs::editors_provider::EditorsProvider;
use structs::kept_lines::KeptLines;
use structs::tree_sweep::TreeSweep;
