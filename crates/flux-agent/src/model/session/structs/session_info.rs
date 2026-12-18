use std::path::PathBuf;

use crate::types::{AgentId, EffortOption, ModeOption};

/// Session metadata, active configuration, and advertised options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SessionInfo {
    pub agent_id: AgentId,
    pub session_id: Option<String>,
    pub title: Option<String>,
    /// Active model ID.
    pub model: Option<String>,
    /// Active mode ID (wire ID from [`SessionInfo::available_modes`]).
    pub mode: String,
    pub available_modes: Vec<ModeOption>,
    /// Active thinking / effort level ID.
    pub effort: Option<String>,
    pub available_efforts: Vec<EffortOption>,
    pub version: Option<String>,
    pub cwd: PathBuf,
    pub tools: Vec<String>,
    /// Commands that only make sense in the terminal CLI.
    pub terminal_commands: Vec<String>,
    pub mcp_servers: Vec<(String, String)>,
    /// Signed-in account email, when reported.
    pub account: Option<String>,
    /// Subscription tier label (e.g. `"Google AI Pro"`), when reported.
    pub tier: Option<String>,
}
