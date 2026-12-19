use std::sync::Arc;

use flux_plugin::log::PluginLog;
use flux_plugin::registry::PluginEntry;
use flux_plugin::runtime::Instance;
use gpui::SharedString;

use crate::plugins::services::plugin_services::Version;

/// A plugin's service.
pub(in crate::plugins::services::plugin_services) struct Service {
    /// None once it stopped by itself.
    pub(in crate::plugins::services::plugin_services) instance: Option<Instance>,
    /// What it runs: a window that starts another version starts it again.
    pub(in crate::plugins::services::plugin_services) version: Version,
    pub(in crate::plugins::services::plugin_services) entry: Arc<PluginEntry>,
    pub(in crate::plugins::services::plugin_services) name: String,
    pub(in crate::plugins::services::plugin_services) log: PluginLog,
    pub(in crate::plugins::services::plugin_services) stopped: Option<(SharedString, SharedString)>,
}
