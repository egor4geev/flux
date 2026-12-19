use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::TextDocumentPositionParams;
use gpui::{Entity, Subscription, WeakEntity};

use crate::base::input::TextInput;
use crate::editor::ui::rename::State;
use crate::workspace::Workspace;

pub struct RenameField {
    pub(in crate::editor::ui::rename) server: LanguageServer,
    /// The document and the cursor position the rename was started at.
    pub(in crate::editor::ui::rename) position: TextDocumentPositionParams,
    pub(in crate::editor::ui::rename) old_name: String,
    pub(in crate::editor::ui::rename) input: Entity<TextInput>,
    pub(in crate::editor::ui::rename) workspace: WeakEntity<Workspace>,
    pub(in crate::editor::ui::rename) state: State,
    pub(in crate::editor::ui::rename) _subscription: Subscription,
}
