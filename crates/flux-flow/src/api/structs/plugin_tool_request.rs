use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use crate::api::RunId;
use crate::model::{FlowId, NodeId};

/// Request passed to [`PluginToolCaller::call_tool`] for a `PluginAction` node.
///
/// [`PluginToolCaller::call_tool`]: crate::PluginToolCaller::call_tool
#[derive(Debug, Clone)]
pub struct PluginToolRequest {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub plugin_id: String,
    pub tool_name: String,
    pub arguments: Value,
    /// Whether the engine has already obtained human approval or verified autonomous execution.
    pub auto_confirm: bool,
    pub cancel: Arc<AtomicBool>,
}
