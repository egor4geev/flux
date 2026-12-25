use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_plugin::api::events::Event;
use flux_plugin::log::{Level, PluginLog};
use flux_plugin::registry::PluginEntry;
use flux_plugin::runtime::{
    HostCall, Instance, InstanceConfig, InstanceRole, MessageKind, PluginMessage,
};
use gpui::{Context, SharedString};
use serde_json::{Map, Value};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::i18n::{tr, trf};
use crate::services::plugin_services::{
    PluginServices, Service, Version, active_store, all_stores,
};
use crate::{DisablePlugin, RestartPlugin, ShowStopDetails};

/// How long Flux waits at quit for the services' `deactivate`.
pub(in crate::services::plugin_services) const QUIT_WAIT: Duration = Duration::from_secs(1);

impl PluginServices {
    pub(crate) fn send_to_running(&self, plugin: &str, event: Event) -> bool {
        let Some(instance) = self
            .services
            .get(plugin)
            .and_then(|service| service.instance.as_ref())
        else {
            return false;
        };
        instance.send_event(event);
        true
    }

    /// The plugin of a service that runs or has stopped.
    pub(crate) fn entry(&self, plugin: &str) -> Option<&Arc<PluginEntry>> {
        self.services.get(plugin).map(|service| &service.entry)
    }

    pub(crate) fn log_service_line(&self, plugin: &str, level: Level, text: &str) {
        if let Some(service) = self.services.get(plugin) {
            service.log.write(level, text);
        }
    }

    pub(in crate::services::plugin_services) fn start(
        &mut self,
        entry: &Arc<PluginEntry>,
        log: &PluginLog,
        settings: Map<String, Value>,
    ) {
        let id: Arc<str> = entry.id().into();
        let version = Version::of(entry);
        if let Some(service) = self.services.get(&id)
            && service.instance.is_some()
            && service.version == version
        {
            return;
        }
        // Another version, or stopped: the old one goes first (its thread ends after its
        // `deactivate`; the new one starts at once).
        self.services.remove(&id);
        log.write(Level::Info, "Starting the service");
        let instance = Instance::start(InstanceConfig {
            entry: entry.clone(),
            role: InstanceRole::Service,
            project_root: None,
            language: crate::i18n::lang_code().to_string(),
            settings,
            messages: self.messages.clone(),
            log: log.clone(),
        });
        self.services.insert(
            id,
            Service {
                instance: Some(instance),
                version,
                entry: entry.clone(),
                name: entry.manifest.name.clone(),
                log: log.clone(),
                stopped: None,
            },
        );
    }

    /// Flux quits: every service gets its `deactivate`, together, for up to [`QUIT_WAIT`].
    pub(in crate::services::plugin_services) fn stop_all(&mut self) {
        let instances: Vec<Instance> = self
            .services
            .drain()
            .filter_map(|(_, service)| service.instance)
            .collect();
        if instances.is_empty() {
            return;
        }
        let (done, ended) = std::sync::mpsc::channel();
        let count = instances.len();
        for instance in instances {
            let done = done.clone();
            std::thread::spawn(move || {
                instance.stop_and_wait(QUIT_WAIT);
                let _ = done.send(());
            });
        }
        let deadline = Instant::now() + QUIT_WAIT;
        for _ in 0..count {
            let left = deadline.saturating_duration_since(Instant::now());
            if ended.recv_timeout(left).is_err() {
                break;
            }
        }
    }

    pub(in crate::services::plugin_services) fn handle_message(
        &mut self,
        message: PluginMessage,
        cx: &mut Context<Self>,
    ) {
        let plugin = message.plugin;
        // A message of a service that was stopped since: nobody to talk to.
        if !self
            .services
            .get(&plugin)
            .is_some_and(|service| service.instance.is_some())
        {
            return;
        }
        match message.kind {
            MessageKind::Started => {
                if let Some(service) = self.services.get(&plugin) {
                    service.log.write(Level::Info, "The service runs");
                }
                // Private approvals that wait for the plugin reach its new instance (API 0.9).
                let started = plugin.clone();
                cx.defer(move |cx| {
                    (cx.global::<crate::PluginHost>().service_started)(&started, cx)
                });
            }
            MessageKind::Logged => {}
            MessageKind::Stopped { error, details } => {
                let Some(service) = self.services.get_mut(&plugin) else {
                    return;
                };
                service.instance = None;
                service.stopped = Some((error.clone().into(), details.into()));
                let name = service.name.clone();
                let id: SharedString = plugin.to_string().into();
                let notification = Notification::error(trf("Plugin “{0}” stopped", &[&name]))
                    .body(error)
                    .group(NotificationGroup::Plugins)
                    .action(tr("Restart"), RestartPlugin(id.clone()))
                    .action(tr("Disable"), DisablePlugin(id.clone()))
                    .action(tr("Details"), ShowStopDetails(id));
                if let Some(store) = active_store(cx) {
                    store.update(cx, |store, cx| store.notify_for_service(notification, cx));
                }
                let stopped_plugin = plugin.clone();
                cx.defer(move |cx| crate::tools::service_stopped(&stopped_plugin, cx));
            }
            MessageKind::Call(call) => self.handle_call(plugin, call, cx),
        }
    }

    /// A call of a service (only the ones it may make reach here: `HostState::service_call`).
    fn handle_call(&mut self, plugin: Arc<str>, call: HostCall, cx: &mut Context<Self>) {
        match call {
            HostCall::Notify { id, .. } => {
                let Some(store) = active_store(cx) else {
                    return;
                };
                self.notifications
                    .insert((plugin.clone(), id), store.downgrade());
                store.update(cx, |store, cx| store.service_call(plugin, call, cx));
            }
            HostCall::UpdateNotification { id, .. }
            | HostCall::SetProgress { id, .. }
            | HostCall::ExpireNotification { id }
            | HostCall::RemoveNotification { id } => {
                let key = (plugin.clone(), id);
                let store = match &call {
                    HostCall::RemoveNotification { .. } => self.notifications.remove(&key),
                    _ => self.notifications.get(&key).cloned(),
                };
                if let Some(store) = store.and_then(|store| store.upgrade()) {
                    store.update(cx, |store, cx| store.service_call(plugin, call, cx));
                }
            }
            HostCall::SetSettingStatus { key, status } => {
                for store in all_stores(cx) {
                    let call = HostCall::SetSettingStatus {
                        key: key.clone(),
                        status: status.clone(),
                    };
                    let plugin = plugin.clone();
                    store.update(cx, |store, cx| store.service_call(plugin, call, cx));
                }
            }
            HostCall::SetSetting { key, value } => {
                crate::base::settings::set_plugin_value(&plugin, &key, value, cx);
            }
            HostCall::ToolRespond {
                call,
                output,
                images,
            } => crate::tools::respond_from_service(self, &plugin, call, output, images, cx),
            HostCall::ToolConfirm { call, card } => {
                crate::tools::confirm_from_service(self, &plugin, call, card, cx)
            }
            HostCall::Claude { call, reply } => {
                // Defer out of `PluginServices::update` so starting/resuming a session (which
                // reads `PluginServices` while building MCP plugin tools) never double-borrows it.
                cx.defer(move |cx| crate::agents::hub::handle(&plugin, call, reply, cx));
            }
            HostCall::Agents { call, reply } => {
                cx.defer(move |cx| crate::agents::hub::handle_agents(call, reply, cx));
            }
            HostCall::Automation { call, reply } => {
                cx.defer(move |cx| {
                    (cx.global::<crate::PluginHost>().automation)(&plugin, call, reply, cx)
                });
            }
            HostCall::ProjectWindow { project, reply } => {
                cx.defer(move |cx| {
                    (cx.global::<crate::PluginHost>().project_window)(&project, reply, cx)
                });
            }
            call @ (HostCall::HelperProgress { .. } | HostCall::Window { .. }) => {
                if let Some(store) = active_store(cx) {
                    store.update(cx, |store, cx| store.service_call(plugin, call, cx));
                }
            }
            other => {
                if let Some(service) = self.services.get(&plugin) {
                    service.log.write(
                        Level::Warn,
                        &format!("The service's call isn't carried out: {other:?}"),
                    );
                }
            }
        }
    }
}
