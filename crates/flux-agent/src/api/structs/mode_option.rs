use crate::ModeRole;

/// A mode offered by an agent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModeOption {
    /// Wire identifier sent back to the agent (`"acceptEdits"`, `"accept-edits"`, `"plan"`, …).
    pub id: String,
    pub name: String,
    pub description: String,
    pub role: ModeRole,
}
