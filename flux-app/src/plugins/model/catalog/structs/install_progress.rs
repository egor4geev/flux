use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};

/// An install from the catalog: the download's progress, its cancel flag.
#[derive(Clone, Default)]
pub struct InstallProgress {
    pub(in crate::plugins) done: Arc<AtomicU64>,
    pub(in crate::plugins) total: Arc<AtomicU64>,
    pub(in crate::plugins) cancel: Arc<AtomicBool>,
    /// Downloaded: unpacking, asking, installing.
    pub(in crate::plugins::model::catalog) installing: Arc<AtomicBool>,
}
