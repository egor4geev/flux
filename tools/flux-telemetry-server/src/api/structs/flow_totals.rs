use serde::{Deserialize, Serialize};

/// Aggregated automation flow outcome counters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowTotals {
    pub success: u64,
    pub fail: u64,
    pub taint: u64,
    pub remote: u64,
}
