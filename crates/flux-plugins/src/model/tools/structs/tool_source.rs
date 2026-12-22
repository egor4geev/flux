use std::sync::Arc;

use flux_plugin::registry::PluginEntry;

pub(in crate::model::tools) struct ToolSource {
    pub(in crate::model::tools) entry: Arc<PluginEntry>,
    pub(in crate::model::tools) use_service: bool,
}
