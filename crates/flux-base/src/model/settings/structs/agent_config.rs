use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

/// Persisted configuration for one agent under `agents.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentConfig {
    pub enabled: bool,
    pub path: Option<PathBuf>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
    pub country_check: bool,
    pub blocked_countries: Vec<String>,
    pub proxy: flux_agent::ProxyConfig,
    pub extra_args: Vec<String>,
    pub custom: BTreeMap<String, Value>,
}
