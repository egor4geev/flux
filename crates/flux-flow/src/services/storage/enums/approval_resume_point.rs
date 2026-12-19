use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::NodeId;

/// Where execution continues once a [`PendingApproval`] is resolved.
///
/// [`PendingApproval`]: crate::PendingApproval
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApprovalResumePoint {
    /// Continue after an explicit `Approval` node via `"approved"` or `"rejected"`.
    ApprovalNode { node_id: NodeId },
    /// Execute a paused `PluginAction` node after approval (applying edited text to `draft_field`).
    PluginActionNode {
        node_id: NodeId,
        plugin_id: String,
        tool_name: String,
        rendered_arguments: Value,
        draft_field: Option<String>,
        output_port: String,
    },
}
