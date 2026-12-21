use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::Uri;

/// A server the session asks: the main one first, then the helpers.
pub struct Source {
    pub(crate) server: LanguageServer,
    pub(crate) uri: Uri,
    /// The server fills documentation and edits in on `completionItem/resolve`.
    pub(crate) resolve_provider: bool,
    /// Its trigger characters (`.`, `:`).
    pub(crate) triggers: Vec<String>,
}
