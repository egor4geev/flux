use std::sync::{Arc, Mutex};

use flux_agent::factory::AgentEvent;
use flux_agent::types::AgentId;
use futures::channel::mpsc as async_mpsc;

use crate::model::factory::ConnectionState;
use crate::process::Process;

/// Live connection to one running `claude` CLI process.
pub struct ClaudeConnection {
    pub(in crate::model::factory) agent_id: AgentId,
    pub(in crate::model::factory) process: Arc<Process>,
    pub(in crate::model::factory) state: Arc<Mutex<ConnectionState>>,
    pub(in crate::model::factory) events: async_mpsc::UnboundedSender<AgentEvent>,
}
