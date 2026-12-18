use std::collections::BTreeMap;

use crate::base::model::settings::AgentConfig;

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            path: None,
            model: None,
            effort: None,
            mode: None,
            country_check: true,
            blocked_countries: vec!["RU".to_string()],
            proxy: flux_agent::ProxyConfig::System,
            extra_args: Vec::new(),
            custom: BTreeMap::new(),
        }
    }
}
