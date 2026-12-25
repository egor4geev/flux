use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::CodeActionOrCommand;

/// A quick fix of a problem and the server that offers it.
#[derive(Clone)]
pub struct ServerFix {
    pub server: LanguageServer,
    pub item: CodeActionOrCommand,
}
