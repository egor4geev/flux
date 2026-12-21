use gpui::{Bounds, Pixels};

use crate::model::lsp::store::LspStore;

impl LspStore {
    /// Last painted screen bounds of the language server status bar item.
    pub fn status_bounds(&self) -> Option<Bounds<Pixels>> {
        self.status_ui.bounds()
    }
}
