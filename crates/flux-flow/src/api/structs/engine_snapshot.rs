use crate::api::{ApprovalSummary, DigestEntry, QueuedEvent};
use crate::model::{Flow, FlowId, ProjectGroup};

/// Read-only point-in-time snapshot of engine state for UI panels (Pulse, sidebar, badges).
#[derive(Debug, Clone)]
pub struct EngineSnapshot {
    pub kill_switch: bool,
    pub keep_awake_held: bool,
    pub active_runs: usize,
    pub active_code_runs: usize,
    pub active_flow_ids: Vec<FlowId>,
    pub flows: Vec<Flow>,
    pub project_groups: Vec<ProjectGroup>,
    /// The approvals for the Pulse, the counts and remote watchers: private ones are not here.
    pub pending_approvals: Vec<ApprovalSummary>,
    /// Private runs' approvals (plugin API 0.9): the app delivers each to its plugin only.
    pub private_approvals: Vec<ApprovalSummary>,
    pub paused_queue: Vec<QueuedEvent>,
    pub digest: Vec<DigestEntry>,
}
