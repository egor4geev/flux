use gpui::{ElementId, SharedString};

use crate::ui::markdown::TextIds;

impl TextIds {
    pub(in crate::ui::markdown) fn id(&self, block: usize, cell: usize) -> ElementId {
        let prefix = match &self.0 {
            Some(prefix) => SharedString::from(format!("{prefix}-text")),
            None => SharedString::new_static("markdown-text"),
        };
        ElementId::NamedInteger(prefix, ((block as u64) << 16) | cell as u64)
    }

    pub(in crate::ui::markdown) fn nested(&self, block: usize) -> Self {
        let base = self.0.as_ref().map_or("markdown", SharedString::as_ref);
        Self(Some(SharedString::from(format!("{base}-c{block}"))))
    }
}
