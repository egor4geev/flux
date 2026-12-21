//! Flux's shared MCP server model (`flux`), serving editor tools (LSP diagnostics, navigation,
//! open files) and plugin tools (API 0.5+) to any agent.
//!
//! Claude receives it as an in-process SDK MCP server (`mcp__flux__<tool>`). ACP agents such as
//! Gemini receive it via a stdio bridge process configured in `session/new.mcpServers`
//! (`mcp_flux_<tool>`).

/// The structs, one per file.
mod structs {
    pub(super) mod mcp_server;
    pub(super) mod tool_output;
}
/// The code: the methods of the types above (named as their files) and the qualified tool names.
mod implementations {
    mod mcp_server;
    pub(super) mod tool_names;
    mod tool_output;
}

pub use crate::api::{McpReply, ToolSpec};
pub use implementations::tool_names::{
    MAX_TOOL_NAME, SERVER, acp_tool_name, claude_tool_name, flux_tool,
};
pub use structs::mcp_server::McpServer;
pub use structs::tool_output::ToolOutput;
