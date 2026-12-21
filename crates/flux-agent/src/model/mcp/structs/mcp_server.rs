use crate::model::mcp::ToolSpec;

/// Stateless JSON-RPC dispatcher for the `flux` MCP server.
#[derive(Debug, Clone, Default)]
pub struct McpServer {
    pub(in crate::model::mcp) tools: Vec<ToolSpec>,
}
