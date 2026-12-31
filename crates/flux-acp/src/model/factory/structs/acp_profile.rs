use std::time::Duration;

use flux_agent::config::SettingField;
use flux_agent::types::{AgentDescriptor, Capabilities, EffortOption, ModeOption};

/// Configuration describing one ACP-speaking CLI agent.
///
/// Adding another ACP agent (e.g. Qwen Code, Codex-ACP) only requires constructing a new
/// [`AcpProfile`] and registering `AcpFactory::new(profile)` in `AgentRegistry`.
#[derive(Debug, Clone)]
pub struct AcpProfile {
    pub descriptor: AgentDescriptor,
    pub capabilities: Capabilities,
    pub settings_schema: Vec<SettingField>,
    /// Executable basenames searched on `PATH` and standard install folders.
    pub binary_names: Vec<String>,
    /// Environment variable overriding the executable path (e.g. `FLUX_AGY_PATH`).
    pub path_env: Option<String>,
    /// Base arguments to start the ACP server (e.g. `["acp"]` for `agy acp`).
    pub acp_args: Vec<String>,
    /// Arguments for interactive login in Flux's terminal (e.g. `["--login"]`).
    pub login_args: Vec<String>,
    /// Default modes known before the first handshake.
    pub default_modes: Vec<ModeOption>,
    /// Default thinking/effort levels known before the first handshake.
    pub default_efforts: Vec<EffortOption>,
    /// Whether this agent supports Antigravity CLI extensions (`agy models`, `agy -p /usage`,
    /// `agy conversations clean --yes <id>`, `agy --conversation <id>`).
    pub antigravity_cli: bool,
    /// How long the CLI waits for an MCP tool, if it gives up at all.
    pub tool_call_limit: Option<Duration>,
    /// Optional explicit MCP bridge command override `(program, prefix_args)` used by tests;
    /// `None` uses `std::env::current_exe()` (`flux --mcp-bridge <endpoint>`).
    pub mcp_bridge_override: Option<(String, Vec<String>)>,
}
