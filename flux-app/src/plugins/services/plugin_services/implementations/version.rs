use flux_plugin::registry::PluginEntry;

use crate::plugins::services::plugin_services::Version;

impl Version {
    pub(in crate::plugins::services::plugin_services) fn of(entry: &PluginEntry) -> Self {
        Version {
            manifest: entry.manifest.clone(),
            dir: entry.files.dir().map(std::path::Path::to_path_buf),
            component: flux_plugin::dev::component_mtime(entry),
        }
    }
}
