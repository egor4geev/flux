use std::collections::HashMap;

use serde_json::Value;

use crate::{AgentSettings, ProxyConfig};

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
