use std::sync::Arc;

use crate::services::host::server::Shared;

/// The plugin's server, if it listens: stopped when the plugin stops (dropped with its store).
#[derive(Default)]
pub(crate) struct Server {
    pub(in crate::services::host::server) running: Option<Arc<Shared>>,
}
