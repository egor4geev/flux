use serde::{Deserialize, Serialize};

/// Aggregated automation flow outcome counters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowTotals {
    pub flow_success: u64,
    pub flow_fail: u64,
    pub flow_taint: u64,
    pub flow_remote: u64,
}
