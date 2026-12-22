//! A plugin's secrets: read, written, deleted, listed.

use std::collections::BTreeMap;

use crate::services::secrets::{META, Place};

/// The secrets of every plugin by service, then account.
pub(in crate::services::secrets) type Secrets = BTreeMap<String, BTreeMap<String, String>>;

/// What a plugin's service starts with.
pub(crate) const SERVICE_PREFIX: &str = "Flux plugin ";

/// The service of a plugin's secrets (their keychain items' service before).
pub fn service(plugin: &str) -> String {
    format!("{SERVICE_PREFIX}{plugin}")
}

pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    Place::current().get(service, account)
}

pub fn set(service: &str, account: &str, secret: &str) -> Result<(), String> {
    Place::current().set(service, account, secret)
}

pub fn delete(service: &str, account: &str) -> Result<(), String> {
    Place::current().delete(service, account)
}

/// Deletes every secret of the service.
pub fn delete_all(service: &str) -> Result<(), String> {
    Place::current().delete_all(service)
}

/// The values of every secret of the service: a plugin's log hides them
/// ([`crate::host::http`]: a token can be in a request's URL).
pub fn values(service: &str) -> Vec<String> {
    if service == META {
        return Vec::new();
    }
    Place::current()
        .change(|secrets| {
            secrets
                .get(service)
                .map(|accounts| accounts.values().cloned().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}
