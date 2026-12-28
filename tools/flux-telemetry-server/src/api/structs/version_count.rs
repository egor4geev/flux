use serde::{Deserialize, Serialize};

/// Active install count grouped by application version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionCount {
    pub app_version: String,
    pub active_installs: u64,
}
