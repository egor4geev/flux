use std::sync::Arc;

use flux_plugin::api::events::Event;
use flux_plugin::log::Level;
use flux_plugin::registry::PluginEntry;
use gpui::{App, Entity, SharedString};
use serde_json::{Map, Value};

use crate::plugins::PluginStore;
use crate::plugins::services::plugin_services::services;
use crate::workspace::Workspace;

/// Manifest entry of a currently running service plugin.
pub(crate) fn service_entry(plugin_id: &str, cx: &App) -> Option<Arc<PluginEntry>> {
    let services = services(cx)?;
    let services = services.read(cx);
    let service = services.services.get(plugin_id)?;
    service.instance.as_ref()?;
    Some(service.entry.clone())
}

/// Running services that expose service-role `[[tools]]` (API ≥ 0.8 and `service = true`).
pub(crate) fn running_tool_services(cx: &App) -> Vec<Arc<PluginEntry>> {
    let Some(services) = services(cx) else {
        return Vec::new();
    };
    services
        .read(cx)
        .services
        .values()
        .filter(|service| {
            service.instance.is_some()
                && service.entry.manifest.supports_service_tools()
                && !service.entry.manifest.tools.is_empty()
        })
        .map(|service| service.entry.clone())
        .collect()
}

/// Writes a diagnostic line to a running service's plugin log.
pub(crate) fn log_line(plugin_id: &str, level: Level, text: &str, cx: &App) {
    if let Some(services) = services(cx)
        && let Some(service) = services.read(cx).services.get(plugin_id)
    {
        service.log.write(level, text);
    }
}

/// The plugin was turned off or removed: its service stops.
pub(crate) fn stop(plugin: &str, cx: &mut App) {
    let Some(services) = services(cx) else {
        return;
    };
    let stopped = services.update(cx, |this, _| {
        if let Some(service) = this.services.remove(plugin) {
            service
                .log
                .write(Level::Info, "The service stopped: the plugin is off");
            true
        } else {
            false
        }
    });
    if stopped {
        crate::plugins::tools::service_stopped(plugin, cx);
    }
}

/// The plugin's settings changed (Settings, once per change): the service gets the new values and
/// `settings-changed`.
pub(crate) fn settings_changed(plugin: &str, values: Map<String, Value>, cx: &mut App) {
    let Some(services) = services(cx) else {
        return;
    };
    let services = services.read(cx);
    if let Some(instance) = services
        .services
        .get(plugin)
        .and_then(|service| service.instance.as_ref())
    {
        instance.set_settings(values);
        instance.send_event(Event::SettingsChanged);
    }
}

/// Broadcasts `Event::AgentsChanged` to every running plugin service (API 0.7).
pub(crate) fn broadcast_agents_changed(cx: &App) {
    let Some(services) = services(cx) else {
        return;
    };
    for service in services.read(cx).services.values() {
        if let Some(instance) = &service.instance {
            instance.send_event(Event::AgentsChanged);
        }
    }
}

/// Why the plugin's service stopped by itself: the line and the whole story.
pub(crate) fn stop_reason(plugin: &str, cx: &App) -> Option<(SharedString, SharedString)> {
    services(cx)?.read(cx).services.get(plugin)?.stopped.clone()
}

/// The plugins' store of the window the user works in (or of the first one).
pub(in crate::plugins::services::plugin_services) fn active_store(
    cx: &App,
) -> Option<Entity<PluginStore>> {
    cx.active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>())
        .and_then(|window| {
            window
                .read(cx)
                .ok()
                .map(|workspace| workspace.plugins.clone())
        })
}

/// The plugins' stores of every window.
pub(in crate::plugins::services::plugin_services) fn all_stores(
    cx: &App,
) -> Vec<Entity<PluginStore>> {
    cx.windows()
        .into_iter()
        .filter_map(|window| window.downcast::<Workspace>())
        .filter_map(|window| {
            window
                .read(cx)
                .ok()
                .map(|workspace| workspace.plugins.clone())
        })
        .collect()
}
