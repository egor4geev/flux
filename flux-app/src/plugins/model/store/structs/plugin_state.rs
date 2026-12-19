use std::sync::Arc;

use flux_plugin::log::PluginLog;
use flux_plugin::registry::PluginEntry;

use crate::plugins::api::PluginStatus;

/// A plugin known to the window.
pub struct PluginState {
    pub entry: Arc<PluginEntry>,
    pub status: PluginStatus,
    pub log: PluginLog,
}
