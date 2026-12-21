use serde_json::Value;

use crate::model::translate::ElicitationField;

/// Metadata kept for an in-flight `elicitation/create` call.
#[derive(Debug, Clone)]
pub struct PendingElicitation {
    pub rpc_id: Value,
    pub tool_use_id: String,
    pub fields: Vec<ElicitationField>,
}
