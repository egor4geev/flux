use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::Uri;

/// A server the session asks: the main one first, then the helpers.
pub(in crate::editor) struct Source {
    pub(in crate::editor) server: LanguageServer,
    pub(in crate::editor) uri: Uri,
    /// The server fills documentation and edits in on `completionItem/resolve`.
    pub(in crate::editor) resolve_provider: bool,
    /// Its trigger characters (`.`, `:`).
    pub(in crate::editor) triggers: Vec<String>,
}
