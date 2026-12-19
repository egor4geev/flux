//! The instances that watch remote-work events: registering, broadcasting, sending to one.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::api::RemoteEvent;
use crate::model::claude_remote::{Watch, Watcher};
use crate::runtime::EventSender;

/// Posts an event to every instance that watches (`RemoteCall::Watch(true)`), of any plugin with
/// the `claude-remote` permission. Called by the app from any thread; it doesn't wait for the
/// plugins. An [`RemoteEvent::Action`] goes only through [`send_to`]: here it is dropped.
pub fn broadcast(event: RemoteEvent) {
    let Some(event) = crate::host::claude_remote::broadcast_event(event) else {
        return;
    };
    for watcher in watchers().lock().unwrap().iter() {
        watcher.events.send(event.clone());
    }
}

/// Posts an event to the watching instances of one plugin: its own pult action.
pub fn send_to(plugin: &str, event: RemoteEvent) {
    let Some(event) = crate::host::claude_remote::event(event) else {
        return;
    };
    for watcher in watchers().lock().unwrap().iter() {
        if &*watcher.plugin == plugin {
            watcher.events.send(event.clone());
        }
    }
}

/// Some instance watches: the app may skip following what nobody hears (the text as it is
/// written).
pub fn watching() -> bool {
    !watchers().lock().unwrap().is_empty()
}

// --- The watchers ---

/// The instances that watch, in the order they began. Only a plugin built for 0.6 or later with
/// the `claude-remote` permission can join: the host checks the permission, and an older plugin
/// has no `watch` to call.
pub(in crate::model::claude_remote) fn watchers() -> &'static Mutex<Vec<Watcher>> {
    static WATCHERS: OnceLock<Mutex<Vec<Watcher>>> = OnceLock::new();
    WATCHERS.get_or_init(Default::default)
}

/// The instance begins to watch.
pub(crate) fn watch(plugin: &Arc<str>, events: &EventSender) -> Watch {
    static TOKENS: AtomicU64 = AtomicU64::new(1);
    let token = TOKENS.fetch_add(1, Ordering::Relaxed);
    watchers().lock().unwrap().push(Watcher {
        token,
        plugin: plugin.clone(),
        events: events.clone(),
    });
    Watch { token }
}
