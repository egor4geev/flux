#[cfg(doc)]
use crate::model::translate::AcpTranslator;
#[cfg(doc)]
use flux_agent::Answer;

use flux_agent::PermissionOption;
use serde_json::Value;

/// Metadata kept for an in-flight `session/request_permission` call so [`AcpTranslator::encode_answer`]
/// can map a Flux [`Answer`] back to the agent's JSON-RPC response.
#[derive(Debug, Clone)]
pub struct PendingPermission {
    pub rpc_id: Value,
    pub tool_use_id: String,
    pub options: Vec<PermissionOption>,
}
