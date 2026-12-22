use crate::api::{PluginToolOutcome, PluginToolRequest};

/// Invokes plugin `[[tools]]` (`PluginServices` / `plugins::tools` in `flux-app`).
pub trait PluginToolCaller: Send + Sync {
    /// Authoritative manifest lookup: whether `(plugin_id, tool_name)` is declared `write = true`.
    /// Returns `None` if unknown — the engine fails closed and treats unknown tools as `write = true`
    /// so a flow JSON (or AI builder) can never bypass approval by setting `write: false`.
    fn is_write_tool(&self, _plugin_id: &str, _tool_name: &str) -> Option<bool> {
        None
    }

    fn call_tool(&self, request: PluginToolRequest) -> PluginToolOutcome;
}
