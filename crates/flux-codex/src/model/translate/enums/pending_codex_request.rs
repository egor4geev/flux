use std::collections::HashMap;

use serde_json::Value;

#[derive(Debug, Clone)]
pub(in crate::model::translate) enum PendingCodexRequest {
    FileChangeApproval {
        rpc_id: Value,
        options: HashMap<String, Value>,
    },
    CommandApproval {
        rpc_id: Value,
        options: HashMap<String, Value>,
        has_cancel: bool,
    },
    PermissionsApproval {
        rpc_id: Value,
        requested_permissions: Value,
    },
    UserInput {
        rpc_id: Value,
        /// `(question_text, wire_question_id)` pairs in display order.
        questions: Vec<(String, String)>,
    },
}
