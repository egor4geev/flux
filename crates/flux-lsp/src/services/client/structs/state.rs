use std::collections::HashMap;
use std::sync::Arc;

use lsp_types::ServerCapabilities;
use serde_json::Value;

use crate::services::client::{Phase, RequestError};

/// Called once with the response (or the reason there is none).
pub(in crate::services::client) type Callback = Box<dyn FnOnce(Result<Value, RequestError>) + Send>;

pub(in crate::services::client) struct State {
    pub(in crate::services::client) phase: Phase,
    pub(in crate::services::client) capabilities: Option<Arc<ServerCapabilities>>,
    /// Requests waiting for a response, by id.
    pub(in crate::services::client) pending: HashMap<i64, Callback>,
    /// Notifications sent before initialization, already framed.
    pub(in crate::services::client) queued: Vec<Vec<u8>>,
    /// Why the server is being stopped by us (a failed `initialize`): the exit reason.
    pub(in crate::services::client) failure: Option<String>,
}
