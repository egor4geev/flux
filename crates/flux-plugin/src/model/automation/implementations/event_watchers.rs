//! The instances that watch automation events: registering, broadcasting, sending to one.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::api::AutomationEvent;
use crate::model::automation::{Watch, Watcher, to_wit_event};
use crate::runtime::EventSender;

// --- Remote watchers (`automation.watch`) ---

pub(in crate::model::automation) static NEXT_WATCHER: AtomicU64 = AtomicU64::new(1);

pub(in crate::model::automation) fn watchers() -> &'static Mutex<Vec<Watcher>> {
    static LIST: OnceLock<Mutex<Vec<Watcher>>> = OnceLock::new();
    LIST.get_or_init(|| Mutex::new(Vec::new()))
}

pub(crate) fn watch(plugin: &str, events: &EventSender) -> Watch {
    let id = NEXT_WATCHER.fetch_add(1, Ordering::Relaxed);
    watchers()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(Watcher {
            id,
            plugin: plugin.to_string(),
            events: events.clone(),
        });
    Watch { id }
}

/// Broadcasts an [`AutomationEvent`] to every instance watching automations.
pub fn broadcast(event: AutomationEvent) {
    let wit_event = to_wit_event(event);
    let list = watchers().lock().unwrap_or_else(|p| p.into_inner());
    for watcher in list.iter() {
        watcher.events.send(wit_event.clone());
    }
}

/// Sends an [`AutomationEvent`] to a specific watching plugin by id.
pub fn send_to(plugin: &str, event: AutomationEvent) {
    let wit_event = to_wit_event(event);
    let list = watchers().lock().unwrap_or_else(|p| p.into_inner());
    for watcher in list.iter() {
        if watcher.plugin == plugin {
            watcher.events.send(wit_event.clone());
        }
    }
}
