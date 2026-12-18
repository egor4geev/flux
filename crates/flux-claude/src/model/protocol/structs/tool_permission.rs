use serde_json::Value;

/// `can_use_tool`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolPermission {
    pub tool_name: String,
    /// "Edit", "Open In Editor" (an MCP tool).
    pub display_name: String,
    pub input: Value,
    pub tool_use_id: String,
    /// A ready label: the file name of an edit, the command's description, the URL.
    pub description: Option<String>,
    /// "Always allow" choices the CLI offers (`PermissionUpdate` objects, sent back as they are).
    pub suggestions: Vec<Value>,
    /// The path that made it ask (outside the project…).
    pub blocked_path: Option<String>,
    /// Why it asks ("Path is outside allowed working directories").
    pub reason: Option<String>,
    /// Claude's own UI is expected (AskUserQuestion, ExitPlanMode), not Allow / Deny.
    pub requires_user_interaction: bool,
    /// Don't preselect Allow.
    pub default_to_no: bool,
    /// Don't offer "always allow".
    pub suppress_always_allow: bool,
    /// The subagent that asks.
    pub agent_id: Option<String>,
    /// The MCP server of the tool.
    pub mcp_server: Option<String>,
}
