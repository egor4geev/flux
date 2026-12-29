use serde::{Deserialize, Serialize};

/// Active install count grouped by operating system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsCount {
    pub os: String,
    pub active_installs: u64,
}
