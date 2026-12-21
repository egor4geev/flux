//! The error of a call the permissions don't allow.

/// The error of a call the permissions don't allow: what the plugin wanted, and what the manifest
/// lacks.
pub(crate) fn missing(what: &str, permission: &str) -> String {
    format!("The plugin may not {what}: no `{permission}` in the permissions of flux-plugin.toml")
}
