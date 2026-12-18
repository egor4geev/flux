use std::sync::Arc;

use flux_plugin::log::PluginLog;
use flux_plugin::registry::PluginEntry;
use gpui::SharedString;

use crate::plugins::PluginStatus;

/// A plugin as the page draws it: taken from the store, so drawing doesn't hold it.
#[derive(Clone)]
pub(in crate::plugins::ui::manager) struct Shown {
    pub(in crate::plugins::ui::manager) id: SharedString,
    pub(in crate::plugins::ui::manager) entry: Arc<PluginEntry>,
    pub(in crate::plugins::ui::manager) status: PluginStatus,
    pub(in crate::plugins::ui::manager) log: PluginLog,
}
