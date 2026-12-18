use std::io::Write;
use std::sync::{Arc, Mutex};

use serde_json::Value;

pub(in crate::services::mcp_bridge) struct PendingCall {
    pub(in crate::services::mcp_bridge) rpc_id: Value,
    pub(in crate::services::mcp_bridge) writer: Arc<Mutex<Box<dyn Write + Send>>>,
}
