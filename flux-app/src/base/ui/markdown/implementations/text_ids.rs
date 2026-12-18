use gpui::ElementId;

use crate::base::ui::markdown::TextIds;

impl TextIds {
    pub(in crate::base::ui::markdown) fn id(&self, block: usize, cell: usize) -> ElementId {
        let prefix = match &self.0 {
            Some(prefix) => gpui::SharedString::from(format!("{prefix}-text")),
            None => gpui::SharedString::new_static("markdown-text"),
        };
        ElementId::NamedInteger(prefix, ((block as u64) << 16) | cell as u64)
    }
}
