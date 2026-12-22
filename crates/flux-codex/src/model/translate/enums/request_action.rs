use flux_agent::AgentEvent;
use serde_json::Value;

/// Action the connection should take when a server -> client request arrives.
#[derive(Debug, Clone)]
pub enum RequestAction {
    /// Reply immediately without surfacing a user card (e.g. `AcceptEdits` or `BypassPermissions`).
    AutoRespond { rpc_id: Value, result: Value },
    /// Surface a [`Pending`] card to the user and wait for [`flux_agent::AgentConnection::answer`].
    ///
    /// [`Pending`]: flux_agent::Pending
    EmitEvents(Vec<AgentEvent>),
}
