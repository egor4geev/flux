use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::{TextDocumentSyncKind, Uri};

/// The editor's document on one of its servers (`Editor::lsp`, the main server first): `didOpen`
/// sent, the server initialized. The store itself is `Editor::lsp_store`.
pub struct LspDocument {
    /// The store's id of the server (unique per start).
    pub(crate) server_id: u64,
    pub(crate) server: LanguageServer,
    pub(crate) uri: Uri,
    /// Version of the text the server has: 0 at `didOpen`, +1 per `didChange`.
    pub(crate) version: i32,
    /// Place of the server among the document's servers (`servers_for_path`): 0 — the main one.
    pub(crate) rank: usize,
    /// A helper server (plugin API 0.4 `secondary`): its completion and hover join the main
    /// server's.
    pub(crate) secondary: bool,
    /// How the server wants `didChange` (from its capabilities).
    pub(crate) sync: TextDocumentSyncKind,
    /// `didSave`: `None` — not wanted; `Some(true)` — with the text.
    pub(crate) save: Option<bool>,
}
