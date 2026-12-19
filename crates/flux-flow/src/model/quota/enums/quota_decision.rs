use flux_agent::AgentId;

use crate::event::PauseReason;
use crate::model::WorkKind;

/// Result of evaluating a `QuotaRouter` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaDecision {
    Selected {
        agent_id: AgentId,
        work_kind: WorkKind,
        output_port: String,
    },
    Pause {
        reason: PauseReason,
        work_kind: WorkKind,
    },
}
