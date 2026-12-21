use serde::{Deserialize, Serialize};

use crate::api::{ApprovalSummary, DigestReason, PauseReason, RunId, RunStatus};
use crate::model::{EdgeId, FlowId, NodeId};

/// Live trace events streamed from `flux-flow` to the UI / Pulse / `flux.remote`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum TraceEvent {
    RunStarted {
        run_id: RunId,
        flow_id: FlowId,
        event_id: String,
        dry_run: bool,
        at_unix: u64,
    },
    NodeStarted {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        dry_run: bool,
    },
    NodeFinished {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        duration_ms: u64,
        port: Option<String>,
        dry_run: bool,
    },
    NodePaused {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        dry_run: bool,
    },
    EdgeTraversed {
        run_id: RunId,
        flow_id: FlowId,
        edge_id: EdgeId,
        dry_run: bool,
    },
    AgentSelected {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        agent_id: String,
        dry_run: bool,
    },
    ApprovalRequested {
        approval: ApprovalSummary,
        dry_run: bool,
    },
    ApprovalResolved {
        approval_id: String,
        run_id: RunId,
        flow_id: FlowId,
        approved: bool,
    },
    EventQueued {
        flow_id: FlowId,
        coalesce_key: String,
        coalesced_count: u32,
        reason: PauseReason,
    },
    EventDroppedWhilePaused {
        flow_id: FlowId,
        event_id: String,
        reason: PauseReason,
    },
    DigestEntryAdded {
        digest_id: String,
        flow_id: FlowId,
        event_id: String,
        label: String,
        reason: DigestReason,
    },
    RunFinished {
        run_id: RunId,
        flow_id: FlowId,
        status: RunStatus,
        summary: String,
        dry_run: bool,
    },
    KillSwitchChanged {
        active: bool,
    },
}
