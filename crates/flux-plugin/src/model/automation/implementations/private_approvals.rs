//! Private approvals: which plugin may resolve which approval.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// --- Private approvals delivered to a plugin (API 0.9) ---

fn private_approval_registry() -> &'static Mutex<HashMap<String, String>> {
    static REG: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Lets `plugin` resolve the private approval `approval_id` the app delivered to it, without the
/// `automations` permission.
pub fn allow_private_approval(plugin: &str, approval_id: &str) {
    private_approval_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(approval_id.to_string(), plugin.to_string());
}

/// Forgets a private approval that was resolved or expired.
pub fn forget_private_approval(approval_id: &str) {
    private_approval_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(approval_id);
}

/// Whether `plugin` may resolve `approval_id` as a private approval delivered to it.
pub fn may_resolve_private_approval(plugin: &str, approval_id: &str) -> bool {
    private_approval_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(approval_id)
        .is_some_and(|owner| owner == plugin)
}
