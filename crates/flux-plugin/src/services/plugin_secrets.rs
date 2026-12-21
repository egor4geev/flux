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
