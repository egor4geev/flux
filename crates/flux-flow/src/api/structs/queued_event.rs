use serde::{Deserialize, Serialize};

use crate::api::{PausePolicy, PauseReason, TriggerEvent};
use crate::model::{FlowId, NodeId};
use crate::queue::PausedCheckpoint;

/// One coalesced entry (or mid-run checkpoint) waiting in the pause queue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueuedEvent {
    pub flow_id: FlowId,
    pub trigger_node_id: NodeId,
    pub coalesce_key: String,
    pub policy: PausePolicy,
    pub reason: PauseReason,
    pub first_queued_at_unix: u64,
    pub last_updated_at_unix: u64,
    /// Earliest known timestamp when retrying makes sense (`resets_at`, quiet hours end, cooldown).
    pub retry_after_unix: Option<u64>,
    /// How many events were coalesced into this single slot (>= 1).
    pub coalesced_count: u32,
    /// Whether a pause notification/pause-branch was already sent for this queued item.
    #[serde(default)]
    pub pause_notified: bool,
    /// Most recent event payload for this context.
    pub latest_event: TriggerEvent,
    /// Optional mid-run checkpoint so resuming does not re-execute nodes before the pause point.
    #[serde(default)]
    pub checkpoint: Option<PausedCheckpoint>,
}
