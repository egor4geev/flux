//! A plugin's secrets as Settings reads and writes them, through the store of
//! [`secrets`](crate::secrets).

use crate::secrets;

/// A plugin's secret, as its `secrets.get` reads it: Settings keeps a plugin's `secret` settings
/// there (API 0.3). It may wait for another Flux writing them — call it off the UI thread.
pub fn plugin_secret(plugin: &str, key: &str) -> Result<Option<String>, String> {
    secrets::get(&secrets::service(plugin), key)
}

/// Saves a plugin's secret (none removes it), as its `secrets.set` does.
pub fn set_plugin_secret(plugin: &str, key: &str, value: Option<&str>) -> Result<(), String> {
    let service = secrets::service(plugin);
    match value {
        Some(value) => secrets::set(&service, key, value),
        None => secrets::delete(&service, key),
    }
}

/// Built-in agent credentials are in a different namespace from all plugin services.
const AGENT_SERVICE: &str = "Flux built-in agent connections";

pub fn agent_api_key(base_url: &str) -> Result<Option<String>, String> {
    secrets::get(AGENT_SERVICE, base_url)
}

pub fn set_agent_api_key(base_url: &str, value: Option<&str>) -> Result<(), String> {
    match value {
        Some(value) => secrets::set(AGENT_SERVICE, base_url, value),
        None => secrets::delete(AGENT_SERVICE, base_url),
    }
}
