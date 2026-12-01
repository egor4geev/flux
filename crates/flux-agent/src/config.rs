//! Per-agent settings schema and persisted configuration.
//!
//! Each [`crate::AgentFactory`] declares its own agent-specific settings via [`SettingField`].
//! Settings -> Agents -> `<Agent>` renders those fields without hardcoding agent-specific UI.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;

/// One option in a [`SettingKind::Select`] setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

/// The kind and default value of an agent-specific setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingKind {
    Bool {
        default: bool,
    },
    Text {
        default: String,
        placeholder: Option<String>,
    },
    Select {
        default: String,
        options: Vec<SelectOption>,
    },
    StringList {
        default: Vec<String>,
        placeholder: Option<String>,
    },
}

/// Declarative definition of an agent-specific setting field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingField {
    /// JSON key stored in [`AgentSettings::custom`].
    pub key: String,
    /// Human-readable label (English source string for `i18n::tr`).
    pub label: String,
    /// Optional secondary explanation shown below the label.
    pub description: Option<String>,
    pub kind: SettingKind,
}

/// Network proxy configuration for an agent (used both for launching the agent process and for
/// checking the country of its outbound IP route).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ProxyConfig {
    /// Inherit the system / environment proxy (and the CLI's own proxy config if any).
    #[default]
    System,
    /// Explicit proxy URL (`"http://127.0.0.1:7890"`, `"socks5://127.0.0.1:1080"`).
    Custom(String),
    /// Direct connection, clearing inherited proxy environment variables for the agent process.
    Direct,
}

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
    pub custom: HashMap<String, Value>,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            executable: None,
            model: None,
            effort: None,
            mode: None,
            country_check: true,
            blocked_countries: vec!["RU".to_string()],
            proxy: ProxyConfig::System,
            extra_args: Vec::new(),
            custom: HashMap::new(),
        }
    }
}

impl AgentSettings {
    pub fn custom_bool(&self, key: &str, default: bool) -> bool {
        self.custom
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(default)
    }

    pub fn custom_str<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.custom
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
    }
}
