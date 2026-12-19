use std::path::PathBuf;
use std::sync::Mutex;

/// Manages all persistent files of `flux-flow` inside a profile directory.
pub struct FlowStorage {
    pub(in crate::services::storage) dir: PathBuf,
    pub(in crate::services::storage) vault_lock: Mutex<u64>,
    pub(in crate::services::storage) log_lock: Mutex<()>,
}
