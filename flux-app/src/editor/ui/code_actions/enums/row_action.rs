use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::CodeActionOrCommand;
use gpui::Action;

pub(in crate::editor::ui::code_actions) enum RowAction {
    /// A server's code action or command.
    Lsp {
        server: LanguageServer,
        item: Box<CodeActionOrCommand>,
    },
    /// A window action (Fix / Explain with Claude).
    Dispatch(Box<dyn Action>),
}
