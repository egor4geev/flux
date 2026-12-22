use serde::{Deserialize, Serialize};

/// Whether an outbound action or approval node asks the user or runs autonomously.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    /// Pause and present an approval card in Flux's Pulse and `flux.remote`.
    #[default]
    RequireApproval,
    /// Run without a card when allowed by the foreign-text security rule and confirmed on the flow.
    FullAutonomy,
}
