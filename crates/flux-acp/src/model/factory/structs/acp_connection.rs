use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use flux_agent::factory::AgentEvent;
use flux_agent::types::AgentId;
use futures::channel::mpsc as async_mpsc;

use crate::mcp_bridge::McpBridgeServer;
use crate::model::factory::ConnectionState;
use crate::process::AcpProcess;

pub(in crate::model::factory) struct AcpConnection {
    pub(in crate::model::factory) agent_id: AgentId,
    pub(in crate::model::factory) cli_path: PathBuf,
    pub(in crate::model::factory) proxy: flux_agent::ProxyConfig,
    pub(in crate::model::factory) antigravity_cli: bool,
    /// The process runs with `--dangerously-skip-permissions` (the agent's setting): it asks
    /// nothing whatever the mode, so the session stays in Bypass.
    pub(in crate::model::factory) skips_permissions: bool,
    pub(in crate::model::factory) process: Arc<AcpProcess>,
    pub(in crate::model::factory) state: Arc<Mutex<ConnectionState>>,
    pub(in crate::model::factory) bridge: Option<Arc<McpBridgeServer>>,
    pub(in crate::model::factory) events_tx: async_mpsc::UnboundedSender<AgentEvent>,
}
