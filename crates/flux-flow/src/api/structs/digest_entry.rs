use serde::{Deserialize, Serialize};

use crate::api::{DigestReason, TriggerEvent};
use crate::model::{FlowId, NodeId};

/// One item in the "While Flux was closed / skipped while paused" manual digest.
/// Stored inside the encrypted vault (`flow-state.bin`) — never plaintext on disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DigestEntry {
    pub digest_id: String,
    pub flow_id: FlowId,
    pub trigger_node_id: NodeId,
    pub coalesce_key: String,
    pub reason: DigestReason,
    pub added_at_unix: u64,
    pub coalesced_count: u32,
    pub event: TriggerEvent,
}
