//! The proxy settings as environment variables of the CLI's processes.

use std::process::Command;

use flux_agent::ProxyConfig;

/// Proxy environment variable names respected by Codex CLI (Rust/reqwest) and sub-tools.
const PROXY_ENV_KEYS: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
];

/// Applies a [`ProxyConfig`] to a [`Command`] before spawning.
pub fn apply_proxy_env(command: &mut Command, proxy: &ProxyConfig) {
    match proxy {
        ProxyConfig::System => {}
        ProxyConfig::Direct => {
            for key in PROXY_ENV_KEYS {
                command.env_remove(key);
            }
        }
        ProxyConfig::Custom(url) => {
            let url = url.trim();
            if !url.is_empty() {
                for key in PROXY_ENV_KEYS {
                    command.env(key, url);
                }
            }
        }
    }
}

/// Proxy environment pairs suitable for [`flux_agent::TerminalCommand::env`].
pub fn proxy_env_pairs(proxy: &ProxyConfig) -> Vec<(String, String)> {
    match proxy {
        ProxyConfig::System => Vec::new(),
        ProxyConfig::Direct => PROXY_ENV_KEYS
            .iter()
            .map(|key| ((*key).to_string(), String::new()))
            .collect(),
        ProxyConfig::Custom(url) => {
            let url = url.trim();
            if url.is_empty() {
                Vec::new()
            } else {
                PROXY_ENV_KEYS
                    .iter()
                    .map(|key| ((*key).to_string(), url.to_string()))
                    .collect()
            }
        }
    }
}

pub(crate) fn is_proxy_key(key: &str) -> bool {
    PROXY_ENV_KEYS.contains(&key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_env_pairs_match_config() {
        assert!(proxy_env_pairs(&ProxyConfig::System).is_empty());
        let custom = proxy_env_pairs(&ProxyConfig::Custom("http://127.0.0.1:7890".into()));
        assert!(custom.contains(&("HTTPS_PROXY".into(), "http://127.0.0.1:7890".into())));
        assert!(custom.contains(&("ALL_PROXY".into(), "http://127.0.0.1:7890".into())));
        let direct = proxy_env_pairs(&ProxyConfig::Direct);
        assert!(direct.contains(&("HTTPS_PROXY".into(), String::new())));
        assert!(direct.contains(&("ALL_PROXY".into(), String::new())));
    }
}
