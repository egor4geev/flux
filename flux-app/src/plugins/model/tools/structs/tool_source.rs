use std::sync::Arc;

use flux_plugin::registry::PluginEntry;

pub(in crate::plugins::model::tools) struct ToolSource {
    pub(in crate::plugins::model::tools) entry: Arc<PluginEntry>,
    pub(in crate::plugins::model::tools) use_service: bool,
}
