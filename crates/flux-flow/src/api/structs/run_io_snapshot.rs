use serde::{Deserialize, Serialize};

use crate::api::{RunId, StepIoRecord};
use crate::model::FlowId;

/// In-memory step I/O snapshot of a run for the Inspector's "Data" tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunIoSnapshot {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub dry_run: bool,
    pub steps: Vec<StepIoRecord>,
    /// A private run: its steps keep their nodes, timing and ports, never their data.
    #[serde(default)]
    pub private: bool,
}
