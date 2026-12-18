use crate::base::icons::IconSource;
use crate::base::model::icon_themes::{Entry, IconTheme};

impl IconTheme {
    /// Drops the entries whose SVG isn't among the plugin's files (they fall back to what comes
    /// next); returns their paths.
    pub(in crate::base::model::icon_themes) fn drop_missing(
        &mut self,
        exists: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        let prefix = format!("plugins/{}/", self.plugin);
        let relative = |entry: &Entry| match &entry.source {
            IconSource::Asset(path) => path.strip_prefix(&prefix).map(str::to_string),
            IconSource::Builtin(_) => None,
        };
        let mut missing = Vec::new();
        let mut keep = |entry: &Entry| match relative(entry) {
            Some(path) if !exists(&path) => {
                if !missing.contains(&path) {
                    missing.push(path);
                }
                false
            }
            _ => true,
        };
        let defaults = &mut self.defaults;
        for slot in [
            &mut defaults.file,
            &mut defaults.folder,
            &mut defaults.folder_open,
        ] {
            if slot.as_ref().is_some_and(|entry| !keep(entry)) {
                *slot = None;
            }
        }
        let rules = &mut self.rules;
        rules.file_names.retain(|_, entry| keep(entry));
        rules.prefixes.retain(|(_, entry)| keep(entry));
        rules.extensions.retain(|_, entry| keep(entry));
        missing.sort();
        missing
    }
}
