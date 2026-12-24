use flux_lsp::lsp_types::CodeActionOrCommand;

use crate::model::code_actions::ServerFix;

impl ServerFix {
    pub fn title(&self) -> &str {
        match &self.item {
            CodeActionOrCommand::Command(command) => &command.title,
            CodeActionOrCommand::CodeAction(action) => &action.title,
        }
    }
}

/// The same offer of the same server.
impl PartialEq for ServerFix {
    fn eq(&self, other: &Self) -> bool {
        self.server.name() == other.server.name() && self.item == other.item
    }
}
