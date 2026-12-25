use std::rc::Rc;

use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::{TextDocumentPositionParams, WorkspaceEdit};
use gpui::{App, Entity, Subscription, Window};

use crate::ui::rename::{Places, State};
use flux_base::input::TextInput;

/// Applies a completed rename `WorkspaceEdit` to open documents and files on disk.
pub type ApplyRenameFn =
    Rc<dyn Fn(&WorkspaceEdit, LanguageServer, &mut Window, &mut App) -> Result<(), String>>;

pub struct RenameField {
    pub(in crate::ui::rename) server: LanguageServer,
    /// The document and the cursor position the rename was started at.
    pub(in crate::ui::rename) position: TextDocumentPositionParams,
    pub(in crate::ui::rename) old_name: String,
    pub(in crate::ui::rename) input: Entity<TextInput>,
    pub(in crate::ui::rename) on_apply: ApplyRenameFn,
    pub(in crate::ui::rename) state: State,
    pub(in crate::ui::rename) places: Places,
    pub(in crate::ui::rename) _subscription: Subscription,
}
