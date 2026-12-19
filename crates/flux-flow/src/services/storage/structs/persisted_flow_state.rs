use serde::{Deserialize, Serialize};

use crate::guards::{DedupStore, GuardTracker};
use crate::queue::{DigestEntry, PausedQueue};
use crate::services::storage::{InFlightRun, PendingApproval};

/// Complete persisted runtime state stored inside encrypted `flow-state.bin`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PersistedFlowState {
    #[serde(default)]
    pub pending_approvals: Vec<PendingApproval>,
    #[serde(default)]
    pub paused_queue: PausedQueue,
    #[serde(default)]
    pub digest: Vec<DigestEntry>,
    #[serde(default)]
    pub dedup: DedupStore,
    #[serde(default)]
    pub guards: GuardTracker,
    #[serde(default)]
    pub in_flight: Vec<InFlightRun>,
    #[serde(default)]
    pub kill_switch: bool,
    #[serde(default)]
    pub next_seq: u64,
}
