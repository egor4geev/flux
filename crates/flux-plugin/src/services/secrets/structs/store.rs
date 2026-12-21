use std::path::PathBuf;
use std::sync::Mutex;

use crate::services::secrets::State;

/// The encrypted secrets in a folder.
pub(in crate::services::secrets) struct Store {
    pub(in crate::services::secrets) dir: PathBuf,
    /// The plugins' threads take turns (other processes — by the lock file).
    pub(in crate::services::secrets) state: Mutex<State>,
}
