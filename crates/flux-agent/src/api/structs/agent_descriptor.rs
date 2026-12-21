use crate::{AgentIcon, AgentId, InstallOption};

/// Static description of an agent registered in [`crate::AgentRegistry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDescriptor {
    pub id: AgentId,
    /// Short name used on buttons and chips: `"Claude"`, `"Gemini"`.
    pub name: String,
    /// Full name used in Welcome and Settings: `"Claude Code"`, `"Google Gemini"`.
    pub full_name: String,
    /// CLI label shown under the full name in Settings: `"Claude Code CLI"`, `"Antigravity CLI"`.
    pub cli_label: String,
    pub icon: AgentIcon,
    /// Primary brand color (RGB hex, e.g. `0xD97757` for Claude, `0x4E8CF7` for Gemini).
    pub brand_color: u32,
    /// Executable basenames to stop in Flux terminals when the country check blocks this agent.
    pub process_names: Vec<String>,
    /// Countries blocked by default for this agent (ISO 3166-1 alpha-2, upper case).
    pub default_blocked_countries: Vec<String>,
    /// Platform-appropriate commands to install this agent's CLI.
    pub install_commands: Vec<InstallOption>,
    pub docs_url: Option<String>,
}
