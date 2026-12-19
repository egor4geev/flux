//! The memory of every running plugin, summed per plugin.

use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::api::PluginMemory;
use crate::model::memory::registry;

/// The stores of the running plugins, in the order they were made.
pub fn snapshot() -> Vec<PluginMemory> {
    let stores = registry().lock().unwrap_or_else(|e| e.into_inner());
    let mut counted = HashSet::new();
    stores
        .iter()
        .map(|(_, store)| PluginMemory {
            id: store.id.clone(),
            name: store.name.clone(),
            role: store.role,
            memory: store.usage.now.load(Ordering::Relaxed),
            peak: store.usage.peak.load(Ordering::Relaxed),
            code: if counted.insert(store.code.id) {
                store.code.bytes
            } else {
                0
            },
            pids: (store.pids)(),
        })
        .collect()
}
