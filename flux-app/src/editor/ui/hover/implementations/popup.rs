use crate::editor::ui::hover::Popup;

impl Popup {
    /// The popup shows something: what comes now is added to it.
    pub(in crate::editor::ui::hover) fn has_content(&self) -> bool {
        !self.blocks.is_empty() || !self.diagnostics.is_empty() || !self.link_blocks.is_empty()
    }
}
