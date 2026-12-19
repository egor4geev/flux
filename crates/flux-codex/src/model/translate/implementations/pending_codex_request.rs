use serde_json::Value;

use crate::model::translate::PendingCodexRequest;

impl PendingCodexRequest {
    pub(in crate::model::translate) fn rpc_id(&self) -> &Value {
        match self {
            Self::FileChangeApproval { rpc_id, .. }
            | Self::CommandApproval { rpc_id, .. }
            | Self::PermissionsApproval { rpc_id, .. }
            | Self::UserInput { rpc_id, .. } => rpc_id,
        }
    }
}
