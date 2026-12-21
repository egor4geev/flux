use serde::{Deserialize, Serialize};

/// Proof that a human approved a specific outbound draft on an upstream `Approval` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovedDraftGrant {
    pub approval_id: String,
    pub target: Option<String>,
    pub text: String,
}
