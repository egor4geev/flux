use serde::{Deserialize, Serialize};

/// Aggregated anonymous stability counters (no stack traces, paths, or logs).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorTotals {
    pub crash: u64,
    pub cli_error: u64,
}
