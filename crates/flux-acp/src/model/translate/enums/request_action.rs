#[cfg(doc)]
use flux_agent::Pending;

use flux_agent::AgentEvent;
use serde_json::Value;

/// Action the connection should take when a `session/request_permission` or `elicitation/create`
/// request arrives from the agent.
#[derive(Debug, Clone)]
pub enum RequestAction {
    /// Reply immediately to the agent without bothering the user (e.g. read-only Flux MCP tools).
    AutoRespond { rpc_id: Value, result: Value },
    /// Surface a [`Pending`] card to the user and wait for [`AgentConnection::answer`].
    EmitEvents(Vec<AgentEvent>),
}
