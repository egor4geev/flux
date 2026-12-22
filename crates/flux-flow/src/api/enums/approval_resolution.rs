use serde::{Deserialize, Serialize};

/// User's decision on a pending approval card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum ApprovalResolution {
    Approve,
    ApproveEdited { edited_text: String },
    Reject,
}
