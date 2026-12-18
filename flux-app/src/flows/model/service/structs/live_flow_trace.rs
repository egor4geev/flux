use std::collections::{HashMap, HashSet};

use flux_flow::{EdgeId, NodeId, RunId, RunStatus};

use crate::flows::model::service::LiveNodeState;

/// Live or most-recent run trace for a single flow (kept in RAM for canvas highlighting).
#[derive(Debug, Clone)]
pub(crate) struct LiveFlowTrace {
    pub run_id: RunId,
    pub dry_run: bool,
    pub running: bool,
    pub selected_agent: Option<String>,
    pub status: Option<RunStatus>,
    pub node_states: HashMap<NodeId, LiveNodeState>,
    pub traversed_edges: HashSet<EdgeId>,
}
