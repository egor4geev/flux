use serde::{Deserialize, Serialize};

use crate::api::{ApprovalSummary, PauseReason, RunId, RunStatus, StepIoRecord};
use crate::model::{EdgeId, FlowId, NodeId};

/// Complete report returned by a dry-run ("Тестовый прогон").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DryRunReport {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub status: RunStatus,
    pub selected_agent: Option<String>,
    pub visited_nodes: Vec<NodeId>,
    pub traversed_edges: Vec<EdgeId>,
    pub steps: Vec<StepIoRecord>,
    pub simulated_approvals: Vec<ApprovalSummary>,
    pub pause_reason: Option<PauseReason>,
    pub summary: String,
    pub tainted_by_foreign_text: bool,
    /// Informational: whether live ingestion would have filtered this event as a self-echo.
    pub would_be_filtered_self_echo: bool,
    /// Informational: whether live ingestion would have routed this event to the stale digest.
    pub would_be_stale_digest: bool,
}
