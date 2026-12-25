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
    /// The panels as a new profile has them: the tools' places and order, the strips, the status
    /// bar and its items. What a project opens with isn't about them and stays.
    pub fn restored(&self) -> Self {
        Self {
            first: self.first,
            console: self.console,
            ..Self::default()
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_panels_keep_what_a_project_opens_with() {
        let panels = PanelsSettings {
            first: FirstPanel::Files,
            console: false,
            title_button: false,
            strips: false,
            status_bar: false,
            breadcrumbs: false,
            tools: ToolLayout {
                hidden: vec!["agents".to_string()],
                ..ToolLayout::default()
            },
            status: BTreeMap::from([("branch".to_string(), false)]),
        };
        let restored = panels.restored();
        assert_eq!(
            (restored.first, restored.console),
            (FirstPanel::Files, false)
        );
        let defaults = PanelsSettings {
            first: FirstPanel::Files,
            console: false,
            ..PanelsSettings::default()
        };
        assert_eq!(restored, defaults);
    }
}
