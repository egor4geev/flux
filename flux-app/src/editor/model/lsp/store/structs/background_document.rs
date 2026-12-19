use std::path::PathBuf;

use flux_lsp::lsp_types::Uri;

/// A file open on a server without an editor (Flux's tools for Claude).
pub(in crate::editor::model::lsp::store) struct BackgroundDocument {
    pub(in crate::editor::model::lsp::store) path: PathBuf,
    pub(in crate::editor::model::lsp::store) uri: Uri,
    /// Of the text the server has: 0 at `didOpen`, +1 per `didChange`.
    pub(in crate::editor::model::lsp::store) version: i32,
    /// `didOpen` sent (the server may still be starting).
    pub(in crate::editor::model::lsp::store) opened: bool,
    /// [`LspStore::background_clock`] at the last use.
    ///
    /// [`LspStore::background_clock`]: crate::editor::model::lsp::store::LspStore::background_clock
    pub(in crate::editor::model::lsp::store) used: u64,
}
