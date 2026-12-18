use flux_plugin::manifest::Manifest;

use crate::plugins::PluginStatus;
use crate::plugins::ui::manager::{Shown, is_on, translated};

impl Shown {
    pub(in crate::plugins::ui::manager) fn manifest(&self) -> &Manifest {
        &self.entry.manifest
    }

    pub(in crate::plugins::ui::manager) fn name(&self) -> String {
        translated(&self.entry, &self.entry.manifest.name).to_string()
    }

    /// On: running, starting, or stopped by itself (the user didn't turn it off).
    pub(in crate::plugins::ui::manager) fn on(&self) -> bool {
        is_on(&self.status)
    }

    pub(in crate::plugins::ui::manager) fn available(&self) -> bool {
        !matches!(self.status, PluginStatus::Unavailable(_))
    }

    /// Whether the search query finds it: the name (as shown or in English), the id, the
    /// description, the authors.
    pub(in crate::plugins::ui::manager) fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let manifest = self.manifest();
        [
            self.name(),
            manifest.name.clone(),
            manifest.id.clone(),
            translated(&self.entry, &manifest.description).to_string(),
            manifest.authors.join(" "),
        ]
        .iter()
        .any(|text| text.to_lowercase().contains(&query))
    }
}
