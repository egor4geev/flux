use std::sync::atomic::{AtomicU64, Ordering};

use crate::GrammarStore;
use crate::services::stores::{StoreCount, registry};

impl StoreCount {
    pub(in crate::services::stores) fn new(language: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let store = GrammarStore {
            language: language.to_string(),
            busy: true,
        };
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((key, store));
        StoreCount { key }
    }

    /// The store went to work (a parse took it) or back to its pool.
    pub(in crate::services::stores) fn set_busy(&self, busy: bool) {
        let mut stores = registry().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, store)) = stores.iter_mut().find(|(key, _)| *key == self.key) {
            store.busy = busy;
        }
    }
}

impl Drop for StoreCount {
    fn drop(&mut self) {
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(key, _)| *key != self.key);
    }
}
