use crate::ui::hover::Popup;

impl Popup {
    /// The popup shows something: what comes now is added to it.
    pub(in crate::ui::hover) fn has_content(&self) -> bool {
        !self.blocks.is_empty() || !self.diagnostics.is_empty() || !self.link_blocks.is_empty()
    }
}
