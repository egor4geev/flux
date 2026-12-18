use crate::types::{Effort, PermissionMode};

/// `system/init`: sent at the start of every turn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Init {
    pub session_id: String,
    /// The resolved model id: "claude-opus-5-5".
    pub model: String,
    pub permission_mode: Option<PermissionMode>,
    pub effort: Option<Effort>,
    pub version: String,
    pub cwd: String,
    pub tools: Vec<String>,
    /// Commands that only make sense in the terminal CLI: hidden in the chat.
    pub terminal_commands: Vec<String>,
    /// MCP servers and their status ("connected", "failed", "needs-auth"…).
    pub mcp_servers: Vec<(String, String)>,
    pub capabilities: Vec<String>,
}
