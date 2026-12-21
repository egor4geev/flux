use std::sync::Arc;

use flux_plugin::log::PluginLog;
use flux_plugin::registry::PluginEntry;
use gpui::SharedString;

use crate::PluginStatus;

/// A plugin as the page draws it: taken from the store, so drawing doesn't hold it.
#[derive(Clone)]
pub(crate) struct Shown {
    pub(crate) id: SharedString,
    pub(crate) entry: Arc<PluginEntry>,
    pub(crate) status: PluginStatus,
    pub(crate) log: PluginLog,
}
