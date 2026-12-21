use std::rc::Rc;

use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::{TextDocumentPositionParams, WorkspaceEdit};
use gpui::{App, Entity, Subscription, Window};

use crate::base::input::TextInput;
use crate::editor::ui::rename::State;

/// Applies a completed rename `WorkspaceEdit` to open documents and files on disk.
pub type ApplyRenameFn =
    Rc<dyn Fn(&WorkspaceEdit, LanguageServer, &mut Window, &mut App) -> Result<(), String>>;

pub struct RenameField {
    pub(in crate::editor::ui::rename) server: LanguageServer,
    /// The document and the cursor position the rename was started at.
    pub(in crate::editor::ui::rename) position: TextDocumentPositionParams,
    pub(in crate::editor::ui::rename) old_name: String,
    pub(in crate::editor::ui::rename) input: Entity<TextInput>,
    pub(in crate::editor::ui::rename) on_apply: ApplyRenameFn,
    pub(in crate::editor::ui::rename) state: State,
    pub(in crate::editor::ui::rename) _subscription: Subscription,
}
