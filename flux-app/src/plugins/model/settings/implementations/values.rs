use gpui::Context;
use serde_json::Value;

use crate::base::settings;
use crate::plugins::PluginStore;

/// `settings.set` (API 0.3): a plugin writes one of its settings — checked against the manifest
/// by `flux-plugin`; none brings back the default. An open page shows it at once (it observes the
/// store); the plugin isn't told `settings-changed` about its own write.
pub(crate) fn set_from_plugin(
    store: &mut PluginStore,
    plugin: &str,
    key: &str,
    value: Option<Value>,
    cx: &mut Context<PluginStore>,
) {
    let _ = store;
    settings::set_plugin_value(plugin, key, value, cx);
    cx.notify();
}

/// Omits the manifest default before the page saves a setting on the UI thread.
pub(in crate::plugins) fn stored_value(value: Value, default: &Value) -> Option<Value> {
    (value != *default).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_overrides_are_stored() {
        let default = Value::Bool(true);
        assert_eq!(stored_value(default.clone(), &default), None);
        assert_eq!(
            stored_value(Value::Bool(false), &default),
            Some(Value::Bool(false))
        );
    }
}
