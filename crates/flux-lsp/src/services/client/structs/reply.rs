use std::sync::Mutex;
use std::sync::mpsc::Sender;

use serde_json::Value;

/// The answer of one `workspace/applyEdit`, written at most once.
pub(in crate::services::client) struct Reply {
    pub(in crate::services::client) id: Value,
    pub(in crate::services::client) name: String,
    pub(in crate::services::client) log: bool,
    pub(in crate::services::client) writer: Mutex<Option<Sender<Vec<u8>>>>,
}
