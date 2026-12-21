use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::services::mcp_bridge::PendingCall;
#[cfg(unix)]
use crate::services::mcp_bridge::UnixCleanup;

/// Host-side MCP bridge listener owned by one live agent session.
pub struct McpBridgeServer {
    pub(in crate::services::mcp_bridge) endpoint: String,
    pub(in crate::services::mcp_bridge) token: String,
    pub(in crate::services::mcp_bridge) stopped: Arc<AtomicBool>,
    pub(in crate::services::mcp_bridge) pending: Arc<Mutex<HashMap<String, PendingCall>>>,
    #[cfg(unix)]
    pub(in crate::services::mcp_bridge) cleanup: UnixCleanup,
}
