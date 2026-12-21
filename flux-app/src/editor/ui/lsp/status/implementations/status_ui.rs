use gpui::{Bounds, Pixels};

use crate::editor::ui::lsp::status::StatusUi;

impl StatusUi {
    /// The last painted screen bounds of the language server status bar item.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.bounds.get()
    }
}
