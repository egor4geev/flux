use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::NodeId;

/// Full input/output captured for a single step — held ONLY in RAM (never written to disk).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepIoRecord {
    pub node_id: NodeId,
    pub input: Value,
    pub output: Value,
    pub duration_ms: u64,
    pub port_taken: Option<String>,
    pub error: Option<String>,
}
