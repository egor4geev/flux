use std::collections::BTreeMap;

use crate::base::model::settings::AgentConfig;

/// Multi-agent configuration (`agents` in `settings.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct AgentsSettings {
    /// Preferred default agent ID (`"claude"`, `"gemini"`, …); `None` uses the registry default.
    pub default: Option<String>,
    /// Open proposed file edits in a diff tab alongside the chat card.
    pub diff_tabs: bool,
    /// Expose Flux LSP/navigation tools and plugin tools to agents over MCP.
    pub flux_tools: bool,
    /// Attach the active editor selection as a chip above the message field.
    pub share_selection: bool,
    /// Restore open project chat tabs on reopen (without starting agent processes until send).
    pub restore_sessions: bool,
    /// Allow `!` shell commands from the chat composer.
    pub shell_commands: bool,
    /// Show OS notifications when an agent finishes or waits for input in the background.
    pub system_notifications: bool,
    /// Per-agent configuration keyed by agent ID.
    pub overrides: BTreeMap<String, AgentConfig>,
}
