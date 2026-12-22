//! The triggers the flows subscribe to, per plugin, and the limits of an emitted trigger.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};

use crate::api::events::Event;
use crate::api::{TriggerSub, automation as wit};
use crate::model::automation::{
    NEXT_WATCHER, SubscriptionRegistry, TriggerListener, TriggerListenerEntry, to_wit_sub,
};
use crate::runtime::{EventSender, InstanceRole};

/// Maximum JSON payload size accepted from `automation.emit` (64 KB).
pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// Maximum images attached to a single trigger event (API 0.10).
pub const MAX_TRIGGER_ATTACHMENTS: usize = 4;

/// Maximum encoded size per image attached to a trigger event (4 MB).
pub const MAX_TRIGGER_ATTACHMENT_BYTES: usize = 4 << 20;

pub(in crate::model::automation) fn subscription_registry() -> &'static Mutex<SubscriptionRegistry>
{
    static REG: OnceLock<Mutex<SubscriptionRegistry>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(SubscriptionRegistry::default()))
}

pub(crate) fn listen_triggers(
    plugin: &str,
    _role: InstanceRole,
    events: &EventSender,
) -> TriggerListener {
    let id = NEXT_WATCHER.fetch_add(1, Ordering::Relaxed);
    let current = {
        let mut reg = subscription_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        reg.listeners.push(TriggerListenerEntry {
            id,
            plugin: plugin.to_string(),
            events: events.clone(),
        });
        reg.by_plugin.get(plugin).cloned().unwrap_or_default()
    };
    if !current.is_empty() {
        events.send(Event::TriggersChanged(
            current.into_iter().map(to_wit_sub).collect(),
        ));
    }
    TriggerListener { id }
}

/// Returns active trigger subscriptions for `plugin`.
pub fn subscriptions_for(plugin: &str) -> Vec<TriggerSub> {
    subscription_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .by_plugin
        .get(plugin)
        .cloned()
        .unwrap_or_default()
}

/// Updates the global active trigger subscription table and notifies every affected plugin instance
/// via `Event::TriggersChanged`.
pub fn set_subscriptions(next: HashMap<String, Vec<TriggerSub>>) {
    let to_notify: Vec<(EventSender, Vec<wit::TriggerSubscription>)> = {
        let mut reg = subscription_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let old = std::mem::replace(&mut reg.by_plugin, next);
        let mut out = Vec::new();
        for listener in &reg.listeners {
            let prev = old.get(&listener.plugin).map(Vec::as_slice).unwrap_or(&[]);
            let curr = reg
                .by_plugin
                .get(&listener.plugin)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if prev != curr {
                out.push((
                    listener.events.clone(),
                    curr.iter().cloned().map(to_wit_sub).collect(),
                ));
            }
        }
        out
    };
    for (events, subs) in to_notify {
        events.send(Event::TriggersChanged(subs));
    }
}
