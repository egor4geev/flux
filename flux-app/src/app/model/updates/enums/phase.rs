use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_update::Version;
use flux_update::install::Prepared;

/// Where an update is.
#[derive(Debug, Clone)]
pub enum Phase {
    Idle,
    Downloading {
        version: Version,
        done: u64,
        total: u64,
        cancel: Arc<AtomicBool>,
    },
    /// Unpacked and its signature checked.
    Preparing {
        version: Version,
    },
    /// Downloaded and checked: it installs when Flux quits to restart.
    Ready(Prepared),
}
