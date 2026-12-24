use std::collections::BTreeMap;

use crate::model::settings::{FirstPanel, PanelsSettings, ToolLayout, status_items};

impl Default for PanelsSettings {
    fn default() -> Self {
        Self {
            first: FirstPanel::default(),
            console: true,
            title_button: true,
            strips: true,
            status_bar: true,
            breadcrumbs: true,
            tools: ToolLayout::default(),
            status: BTreeMap::new(),
        }
    }
}

impl PanelsSettings {
    /// Whether the status bar shows the item `id`: the user's choice, or the default; an item
    /// Flux doesn't know (a plugin's) is shown until turned off.
    pub fn status_shown(&self, id: &str) -> bool {
        self.status.get(id).copied().unwrap_or_else(|| {
            status_items()
                .iter()
                .find(|item| item.id == id)
                .is_none_or(|item| item.shown)
        })
    }
}
