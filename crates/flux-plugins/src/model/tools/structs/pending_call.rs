use flux_plugin::api::tools::Confirmation;
use serde_json::Value;

use crate::api::PluginTool;

/// A call of a plugin's tool in progress in a session.
pub(in crate::model::tools) struct PendingCall {
    /// The CLI's request: the answer goes back with it; the card is a question under this id.
    pub(in crate::model::tools) request: String,
    pub(in crate::model::tools) tool: PluginTool,
    pub(in crate::model::tools) tool_use_id: Option<String>,
    pub(in crate::model::tools) input: Value,
    /// The plugin's card on screen.
    pub(in crate::model::tools) card: Option<Confirmation>,
}
