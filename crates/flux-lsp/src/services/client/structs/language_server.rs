use std::sync::Arc;

use crate::services::client::{ProcessGuard, Shared};

/// A handle to a running server; cheap to clone, usable from any thread.
#[derive(Clone)]
pub struct LanguageServer {
    pub(in crate::services::client) shared: Arc<Shared>,
    /// Kills the process when the last handle is gone.
    pub(in crate::services::client) process: Arc<ProcessGuard>,
}
