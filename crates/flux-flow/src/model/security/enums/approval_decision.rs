use crate::model::security::ApprovalReason;

/// Decision made by Flux before executing an outbound write action or plugin `write = true` tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalDecision {
    /// Execute without showing an approval card (still recorded in run trace/steps).
    AutoApprove,
    /// Execute without showing a second card because an upstream human approval grant matched
    /// both concrete target and concrete text; the caller MUST consume the grant immediately.
    AutoApproveByGrant,
    /// Pause and require explicit human approval (overrides `plugins.confirm_tools = false`).
    RequireApproval { reason: ApprovalReason },
}
