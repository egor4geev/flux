//! File timestamps and change detection for plugins under development.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use flux_plugin::registry::PluginEntry;

use crate::plugins::model::store::PluginState;

/// The declarative files of a plugin under development with their times of change: its manifest
/// and the files it names (queries, grammars, themes, icon sets). A change reloads it.
pub(in crate::plugins) fn declarative_files(
    entry: &PluginEntry,
) -> Vec<(String, Option<SystemTime>)> {
    let Some(dir) = entry.files.dir() else {
        return Vec::new();
    };
    std::iter::once(flux_plugin::registry::MANIFEST)
        .chain(entry.manifest.named_files())
        .map(|file| {
            let modified = std::fs::metadata(dir.join(file))
                .and_then(|meta| meta.modified())
                .ok();
            (file.to_string(), modified)
        })
        .collect()
}

/// Checks a watched plugin's files for a reload on the window thread during the dev watch tick.
pub(in crate::plugins) fn dev_change(
    plugin: &PluginState,
    dev_components: &HashMap<Arc<str>, Option<SystemTime>>,
    dev_files: &HashMap<Arc<str>, Vec<(String, Option<SystemTime>)>>,
) -> Option<(String, &'static str)> {
    let now = flux_plugin::dev::component_mtime(&plugin.entry);
    let component = now.is_some()
        && dev_components
            .get(plugin.id())
            .is_none_or(|known| *known != now);
    // A query, a theme or the manifest edited: the plugin is read again (stage 8.3).
    let files = dev_files
        .get(plugin.id())
        .is_some_and(|known| *known != declarative_files(&plugin.entry));
    let why = match (component, files) {
        (true, _) => "The component changed: reloading",
        (false, true) => "Its files changed: reloading",
        (false, false) => return None,
    };
    Some((plugin.id().to_string(), why))
}
