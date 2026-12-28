use serde::{Deserialize, Serialize};

/// Active install count grouped by CPU architecture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchCount {
    pub arch: String,
    pub active_installs: u64,
}
