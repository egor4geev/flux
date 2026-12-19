//! The grants of one call of a flow into a plugin.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// --- Grants of the automation behind a tool call (`tools.call-grants`, API 0.9) ---

/// By call id: the plugin the call went to, and the targets its automation binds.
type CallGrants = HashMap<u64, (String, Vec<String>)>;

fn call_grant_registry() -> &'static Mutex<CallGrants> {
    static REG: OnceLock<Mutex<CallGrants>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Records the targets the automation behind tool call `call` of `plugin` bound: set by the app
/// before it sends `tool-called`, cleared with [`clear_call_grants`] when the call ends. No
/// grants — nothing is kept.
pub fn set_call_grants(plugin: &str, call: u64, grants: Vec<String>) {
    let mut reg = call_grant_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if grants.is_empty() {
        reg.remove(&call);
    } else {
        reg.insert(call, (plugin.to_string(), grants));
    }
}

/// Forgets the grants of a call that ended (answered, cancelled, its plugin stopped).
pub fn clear_call_grants(call: u64) {
    call_grant_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(&call);
}

/// The grants of `plugin`'s call `call`; another plugin's call gives none.
pub(crate) fn call_grants(plugin: &str, call: u64) -> Vec<String> {
    call_grant_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&call)
        .filter(|(owner, _)| owner == plugin)
        .map(|(_, grants)| grants.clone())
        .unwrap_or_default()
}
