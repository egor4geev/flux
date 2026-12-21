use serde_json::Value;

/// A tool an agent may call: Flux's own, or a plugin's (prefixed with the plugin name).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    /// Tool name without the server prefix: `"get_diagnostics"`, `"fluxgram_read_chat"`.
    pub name: String,
    /// Human-readable title: `"Get Diagnostics"`.
    pub title: String,
    /// Description for the model.
    pub description: String,
    /// JSON Schema for the tool arguments.
    pub input_schema: Value,
    /// Read-only tools are auto-approved without a permission card.
    pub read_only: bool,
    /// Write tools that show their own confirmation card inside Flux (`tools.confirm`):
    /// auto-approved at the agent protocol layer so the user isn't prompted twice.
    pub self_confirm: bool,
}
