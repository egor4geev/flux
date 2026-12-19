use serde::{Deserialize, Serialize};

use crate::event::{RunId, TriggerEvent};
use crate::model::{FlowId, NodeId};

/// Record of a currently executing run saved inside encrypted `flow-state.bin` so a crash mid-run
/// moves the interrupted event into the digest on next startup instead of losing it to dedup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InFlightRun {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub trigger_node_id: NodeId,
    pub coalesce_key: String,
    pub started_at_unix: u64,
    pub event: TriggerEvent,
}
