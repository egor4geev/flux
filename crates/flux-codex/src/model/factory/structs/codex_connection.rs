use std::sync::{Arc, Mutex};

use flux_agent::factory::AgentEvent;
use flux_agent::mcp_bridge::McpBridgeServer;
use flux_agent::types::AgentId;
use futures::channel::mpsc as async_mpsc;

use crate::model::factory::ConnectionState;
use crate::private::PrivateSession;
use crate::process::AppServerProcess;

pub(in crate::model::factory) struct CodexConnection {
    pub(in crate::model::factory) agent_id: AgentId,
    pub(in crate::model::factory) process: Arc<AppServerProcess>,
    pub(in crate::model::factory) state: Arc<Mutex<ConnectionState>>,
    pub(in crate::model::factory) bridge: Option<Arc<McpBridgeServer>>,
    pub(in crate::model::factory) events_tx: async_mpsc::UnboundedSender<AgentEvent>,
    /// A hidden session's private state directory, removed once the app-server is gone.
    pub(in crate::model::factory) private: Option<Arc<PrivateSession>>,
}
