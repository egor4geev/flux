use serde::{Deserialize, Serialize};

/// Aggregated anonymous stability counters (no stack traces, paths, or logs).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorTotals {
    pub crash_by_reason: Vec<serde_json::Value>,
    pub cli_errors_by_provider_reason: Vec<serde_json::Value>,
    pub region_block: u64,
    pub crash: u64,
    pub cli_error: u64,
}
