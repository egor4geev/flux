use std::sync::Arc;

#[cfg(doc)]
use crate::services::client::LanguageServer;
use crate::services::client::Shared;

/// Kills the process when the last [`LanguageServer`] is dropped.
pub(in crate::services::client) struct ProcessGuard {
    pub(in crate::services::client) shared: Arc<Shared>,
}
