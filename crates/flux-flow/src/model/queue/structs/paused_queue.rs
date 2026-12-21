use serde::{Deserialize, Serialize};

use crate::api::QueuedEvent;

/// Persisted pause queue (serialized inside encrypted `flow-state.bin`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PausedQueue {
    pub(in crate::model::queue) items: Vec<QueuedEvent>,
}
