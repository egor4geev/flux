use serde::{Deserialize, Serialize};

/// Why an outbound write requires human approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalReason {
    /// Node or action is configured with `ApprovalMode::RequireApproval`.
    NodePolicy,
    /// Flow has not had full autonomy explicitly confirmed by the user.
    AutonomyNotConfirmed,
    /// Run received foreign text and wrote/modified code: all outbound actions require approval.
    ForeignTextWithCodeWrite,
    /// Run received foreign text and attempts to send outside the triggering chat or task.
    ForeignTextCrossTarget,
    /// Run received foreign text and destination target could not be verified as the origin.
    ForeignTextUnknownTarget,
}
