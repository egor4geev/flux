use std::path::PathBuf;

use flux_agent::config::SettingField;
use flux_agent::types::{AgentDescriptor, Capabilities};

/// [`AgentFactory`] backed by OpenAI Codex CLI (`codex app-server --stdio`).
///
/// [`AgentFactory`]: flux_agent::AgentFactory
pub struct CodexFactory {
    pub(in crate::model::factory) descriptor: AgentDescriptor,
    pub(in crate::model::factory) capabilities: Capabilities,
    pub(in crate::model::factory) settings_schema: Vec<SettingField>,
    /// Optional explicit MCP bridge command override `(program, prefix_args)` used by tests;
    /// `None` uses `std::env::current_exe()` (`flux --mcp-bridge <endpoint>`).
    pub(in crate::model::factory) mcp_bridge_override: Option<(String, Vec<String>)>,
    /// Parent of hidden sessions' private directories; `None` uses
    /// [`crate::private::private_root`] (tests pass a temporary one).
    pub(in crate::model::factory) private_root: Option<PathBuf>,
}
