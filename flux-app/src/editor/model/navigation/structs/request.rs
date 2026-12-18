use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::{Position, Uri};
use gpui::Entity;

use crate::editor::Editor;

/// What a request about the active document needs.
pub(crate) struct Request {
    pub editor: Entity<Editor>,
    pub server: LanguageServer,
    pub uri: Uri,
    /// The primary cursor, as a character index and as an LSP position.
    pub cursor: usize,
    pub position: Position,
}
