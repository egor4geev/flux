use serde_json::Value;

use crate::model::session::{PendingKind, PermissionOption};

/// A blocking request waiting for user action.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// Request identifier echoed back in [`crate::AgentConnection::answer`].
    pub id: String,
    pub tool_use_id: String,
    pub tool: String,
    pub display_name: String,
    pub description: Option<String>,
    pub input: Value,
    pub kind: PendingKind,
    /// Claude "always allow" permission suggestions.
    pub suggestions: Vec<Value>,
    /// ACP permission choices (`Allow`, `Allow Always`, `Deny`, …).
    pub permission_options: Vec<PermissionOption>,
    pub blocked_path: Option<String>,
    pub reason: Option<String>,
    pub default_to_no: bool,
    pub suppress_always_allow: bool,
    pub from_agent: bool,
}
