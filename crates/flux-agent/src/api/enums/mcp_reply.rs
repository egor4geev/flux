use serde_json::Value;

/// Action to take for an incoming JSON-RPC MCP message.
#[derive(Debug, Clone, PartialEq)]
pub enum McpReply {
    /// Respond immediately with this JSON-RPC object.
    Respond(Value),
    /// Notification that needs no response on a plain stdio transport (on Claude's control channel,
    /// wrap `{}` as a control response).
    Notification,
    /// Tool invocation delegated to the Flux window; reply later with [`McpServer::result`].
    ///
    /// [`McpServer::result`]: crate::McpServer::result
    Call {
        id: Value,
        name: String,
        arguments: Value,
        /// Optional tool-call ID tying the call to its step in the transcript.
        tool_use_id: Option<String>,
    },
}
