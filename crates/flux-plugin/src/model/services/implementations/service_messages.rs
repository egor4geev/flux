//! Joining a plugin's service and sending messages between its instances.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::api::events::Event;
use crate::model::services::{Member, Members, Membership};
use crate::runtime::{EventSender, InstanceRole};

/// The instances of the plugins with a service, by plugin id.
pub(in crate::model::services) fn members() -> &'static Mutex<HashMap<Arc<str>, Members>> {
    static MEMBERS: OnceLock<Mutex<HashMap<Arc<str>, Members>>> = OnceLock::new();
    MEMBERS.get_or_init(Default::default)
}

/// The instance of a plugin with a service joins: a window's instance is told to the service
/// (`window-opened`; one that replaces an instance of the same window — a restart — is told as
/// `window-closed` first).
pub(crate) fn join(plugin: &Arc<str>, role: InstanceRole, events: &EventSender) -> Membership {
    static TOKENS: AtomicU64 = AtomicU64::new(1);
    let token = TOKENS.fetch_add(1, Ordering::Relaxed);
    let member = Member {
        token,
        events: events.clone(),
    };
    let mut all = members().lock().unwrap();
    let members = all.entry(plugin.clone()).or_default();
    match role {
        InstanceRole::Service => members.service = Some(member),
        InstanceRole::Window(window) => {
            let replaced = members.windows.insert(window, member).is_some();
            if let Some(service) = &members.service {
                if replaced {
                    service.events.send(Event::WindowClosed(window));
                }
                service.events.send(Event::WindowOpened(window));
            }
        }
    }
    Membership {
        plugin: plugin.clone(),
        role,
        token,
    }
}

/// Sends a message from a window's instance to the service: it comes as
/// `service-message(some(window), message)`.
pub(crate) fn to_service(plugin: &str, window: u64, message: String) -> Result<(), String> {
    let all = members().lock().unwrap();
    let service = all.get(plugin).and_then(|members| members.service.as_ref());
    match service {
        Some(service)
            if service
                .events
                .send(Event::ServiceMessage((Some(window), message))) =>
        {
            Ok(())
        }
        _ => Err("The plugin's service isn't running".into()),
    }
}

/// Sends a message from the service to a window's instance, or to every one (none): it comes as
/// `service-message(none, message)`. A message to every window when there is none does nothing.
pub(crate) fn to_windows(plugin: &str, window: Option<u64>, message: String) -> Result<(), String> {
    let all = members().lock().unwrap();
    let windows = all.get(plugin).map(|members| &members.windows);
    match window {
        Some(window) => match windows.and_then(|windows| windows.get(&window)) {
            Some(member) if member.events.send(Event::ServiceMessage((None, message))) => Ok(()),
            _ => Err(format!("The window {window} is gone")),
        },
        None => {
            for member in windows.into_iter().flat_map(BTreeMap::values) {
                member
                    .events
                    .send(Event::ServiceMessage((None, message.clone())));
            }
            Ok(())
        }
    }
}

/// The windows with a running instance of the plugin, by id.
pub(crate) fn windows(plugin: &str) -> Vec<u64> {
    let all = members().lock().unwrap();
    all.get(plugin)
        .map(|members| members.windows.keys().copied().collect())
        .unwrap_or_default()
}

/// The plugin's service has joined (it may still be in `activate`).
pub fn service_running(plugin: &str) -> bool {
    let all = members().lock().unwrap();
    all.get(plugin)
        .is_some_and(|members| members.service.is_some())
}
