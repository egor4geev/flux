use std::collections::HashMap;
use std::sync::Arc;

use flux_plugin::api::events::Event;
use flux_plugin::log::PluginLog;
use flux_plugin::registry::PluginEntry;
use flux_plugin::runtime::PluginMessage;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext as _, Context, Entity};
use serde_json::{Map, Value};

use crate::plugins::services::plugin_services::{GlobalServices, PluginServices};

pub fn init(cx: &mut App) {
    let services = cx.new(|cx: &mut Context<PluginServices>| {
        let (messages, mut receiver) = unbounded::<PluginMessage>();
        let pump = cx.spawn(async move |this, cx| {
            while let Some(message) = receiver.next().await {
                if this
                    .update(cx, |this, cx| this.handle_message(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let quit = cx.on_app_quit(|this, _| {
            this.stop_all();
            async {}
        });
        PluginServices {
            services: HashMap::new(),
            messages,
            notifications: HashMap::new(),
            _pump: pump,
            _quit: quit,
        }
    });
    cx.set_global(GlobalServices(services));
}

pub(in crate::plugins::services::plugin_services) fn services(
    cx: &App,
) -> Option<Entity<PluginServices>> {
    cx.try_global::<GlobalServices>()
        .map(|global| global.0.clone())
}

/// A window starts the plugin (`entry`, with `service = true`): its service starts unless it runs
/// this version already. `log` is the window's log of the plugin: the service writes there too.
pub(crate) fn window_started(
    entry: &Arc<PluginEntry>,
    log: &PluginLog,
    settings: Map<String, Value>,
    cx: &mut App,
) {
    if !entry.manifest.service || entry.manifest.wasm.is_none() {
        return;
    }
    let Some(services) = services(cx) else {
        return;
    };
    services.update(cx, |this, _| this.start(entry, log, settings));
}

/// Starts an enabled `service = true` plugin even when no project window is open (e.g. a trigger
/// source referenced by an enabled automation flow). Returns `true` if the service is running.
pub(crate) fn ensure_started(plugin_id: &str, cx: &mut App) -> bool {
    let Some(services) = services(cx) else {
        return false;
    };
    if services
        .read(cx)
        .services
        .get(plugin_id)
        .is_some_and(|service| service.instance.is_some())
    {
        return true;
    }
    if !crate::base::settings::plugin_enabled(plugin_id, cx) {
        return false;
    }
    let dev = crate::base::settings::dev_plugins(cx);
    let scan = flux_plugin::registry::scan(crate::plugins::bundled::plugins(), &dev);
    let Some(entry) = scan.plugins.into_iter().find(|entry| {
        entry.id() == plugin_id
            && entry.problem.is_none()
            && entry.manifest.service
            && entry.manifest.wasm.is_some()
    }) else {
        return false;
    };
    let entry = Arc::new(entry);
    let log = PluginLog::open(plugin_id);
    let values = crate::plugins::settings_values(&entry, cx);
    services.update(cx, |this, _| this.start(&entry, &log, values));
    true
}

/// Sends an event directly to a running plugin service instance. Returns `true` if delivered.
pub(crate) fn send_to(plugin_id: &str, event: Event, cx: &App) -> bool {
    let Some(services) = services(cx) else {
        return false;
    };
    let services = services.read(cx);
    let Some(instance) = services
        .services
        .get(plugin_id)
        .and_then(|service| service.instance.as_ref())
    else {
        return false;
    };
    instance.send_event(event);
    true
}
