use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;

use crate::ProxyConfig;

/// Runtime settings for a single agent, passed to [`crate::AgentFactory`] methods.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentSettings {
    pub enabled: bool,
    /// User-chosen CLI executable; `None` searches `PATH` and standard install folders.
    pub executable: Option<PathBuf>,
    /// Preferred default model ID for new sessions; `None` uses the agent's default.
    pub model: Option<String>,
    /// Preferred default thinking / effort level ID; `None` uses the agent's default.
    pub effort: Option<String>,
    /// Preferred default mode ID; `None` uses the agent's default.
    pub mode: Option<String>,
    /// Whether the IP country guard applies to this agent.
    pub country_check: bool,
    /// ISO 3166-1 alpha-2 country codes (upper case) blocked for this agent.
    pub blocked_countries: Vec<String>,
    /// Proxy routing for this agent's processes and country check.
    pub proxy: ProxyConfig,
    /// Additional CLI arguments appended when launching the agent.
    pub extra_args: Vec<String>,
    /// Agent-specific settings keyed by [`SettingField::key`].
    ///
    /// [`SettingField::key`]: crate::SettingField::key
    pub custom: HashMap<String, Value>,
}
