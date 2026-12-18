//! What the running plugins take, for the memory report (release 0.9.0): each store's linear
//! memory now and at most, its compiled code, the programs it started.
//!
//! The counts cost nothing while nobody looks: the store's limiter ([`CountingLimits`]) adds what
//! the memories grow by to atomics, and [`snapshot`] reads them. A store registers itself when it
//! is made and leaves when it is dropped ([`Registration`]); an instance whose project root
//! changes gets a new store, and its counts start anew. The instances of a plugin run one compiled
//! code (`runtime::component`): the first of them listed counts it.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use wasmtime::{ResourceLimiter, StoreLimits};

use crate::runtime::InstanceRole;

/// One store of a running plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMemory {
    pub id: Arc<str>,
    /// The plugin's name from its manifest.
    pub name: String,
    pub role: InstanceRole,
    /// The bytes of its linear memories now. They only grow: WebAssembly gives nothing back.
    pub memory: usize,
    /// The most they have been in this store.
    pub peak: usize,
    /// The size of its compiled code in memory (mapped from the cache file, outside Flux's
    /// footprint); 0 when an instance listed before runs the same code, or the plugin has none.
    pub code: usize,
    /// The programs it started (helpers among them) that are still running.
    pub pids: Vec<u32>,
}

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

/// The compiled code a store runs: which code (the plugin's instances share one) and its bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Code {
    /// Tells the shared code apart; 0 for none.
    pub(crate) id: usize,
    pub(crate) bytes: usize,
}

/// The linear memories of a store: now and at most.
#[derive(Default)]
pub(crate) struct Usage {
    now: AtomicUsize,
    peak: AtomicUsize,
}

/// The store's limits ([`StoreLimits`]) that also count what its memories take.
pub(crate) struct CountingLimits {
    inner: StoreLimits,
    usage: Arc<Usage>,
}

impl CountingLimits {
    pub(crate) fn new(inner: StoreLimits, usage: Arc<Usage>) -> Self {
        CountingLimits { inner, usage }
    }
}

impl ResourceLimiter for CountingLimits {
    /// Called as a memory is made (`current` zero) and as it grows.
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let allowed = self.inner.memory_growing(current, desired, maximum)?;
        if allowed {
            let added = desired.saturating_sub(current);
            let now = self.usage.now.fetch_add(added, Ordering::Relaxed) + added;
            self.usage.peak.fetch_max(now, Ordering::Relaxed);
        }
        Ok(allowed)
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.inner.memory_grow_failed(error)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.inner.table_growing(current, desired, maximum)
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.inner.table_grow_failed(error)
    }

    fn instances(&self) -> usize {
        self.inner.instances()
    }

    fn tables(&self) -> usize {
        self.inner.tables()
    }

    fn memories(&self) -> usize {
        self.inner.memories()
    }
}

/// The programs a store started: read when the report asks.
pub(crate) type Pids = Box<dyn Fn() -> Vec<u32> + Send + Sync>;

struct Registered {
    id: Arc<str>,
    name: String,
    role: InstanceRole,
    code: Code,
    usage: Arc<Usage>,
    pids: Pids,
}

fn registry() -> &'static Mutex<Vec<(u64, Registered)>> {
    static STORES: OnceLock<Mutex<Vec<(u64, Registered)>>> = OnceLock::new();
    STORES.get_or_init(Default::default)
}

/// A store in the registry; dropped with the store, it leaves.
pub(crate) struct Registration {
    key: u64,
}

impl Registration {
    pub(crate) fn new(
        id: Arc<str>,
        name: String,
        role: InstanceRole,
        code: Code,
        usage: Arc<Usage>,
        pids: Pids,
    ) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let store = Registered {
            id,
            name,
            role,
            code,
            usage,
            pids,
        };
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((key, store));
        Registration { key }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(key, _)| *key != self.key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasmtime::StoreLimitsBuilder;

    #[test]
    fn growth_is_counted_and_refused_growth_is_not() {
        let usage = Arc::new(Usage::default());
        let mut limits = CountingLimits::new(
            StoreLimitsBuilder::new().memory_size(1 << 20).build(),
            usage.clone(),
        );
        assert!(limits.memory_growing(0, 64 << 10, None).unwrap());
        assert!(limits.memory_growing(64 << 10, 256 << 10, None).unwrap());
        // A second memory (a component may have several).
        assert!(limits.memory_growing(0, 64 << 10, None).unwrap());
        // Over the limit: refused, not counted.
        assert!(!limits.memory_growing(256 << 10, 2 << 20, None).unwrap());
        assert_eq!(usage.now.load(Ordering::Relaxed), 320 << 10);
        assert_eq!(usage.peak.load(Ordering::Relaxed), 320 << 10);
    }

    #[test]
    fn a_store_is_listed_while_it_lives() {
        let usage = Arc::new(Usage::default());
        usage.now.store(5, Ordering::Relaxed);
        usage.peak.store(7, Ordering::Relaxed);
        let id: Arc<str> = "test.memory-registry".into();
        let listed = || {
            snapshot()
                .into_iter()
                .filter(|store| store.id == id)
                .collect::<Vec<_>>()
        };
        // Odd: never the address of a shared code (`runtime::code_of`), which is aligned.
        let code = Code { id: 1, bytes: 42 };
        let registration = Registration::new(
            id.clone(),
            "Registry".into(),
            InstanceRole::Service,
            code,
            usage,
            Box::new(|| vec![7, 8]),
        );
        let stores = listed();
        assert_eq!(stores.len(), 1);
        assert_eq!(
            (stores[0].memory, stores[0].peak, stores[0].code),
            (5, 7, 42)
        );
        assert_eq!(stores[0].pids, [7, 8]);
        drop(registration);
        assert!(listed().is_empty());
    }

    #[test]
    fn shared_code_is_counted_once() {
        let id: Arc<str> = "test.memory-shared-code".into();
        let listed = || {
            snapshot()
                .into_iter()
                .filter(|store| store.id == id)
                .map(|store| (store.role, store.code))
                .collect::<Vec<_>>()
        };
        let register = |role, code| {
            Registration::new(
                id.clone(),
                "Shared".into(),
                role,
                code,
                Arc::new(Usage::default()),
                Box::new(Vec::new),
            )
        };
        // Odd ids: never the address of a real shared code.
        let shared = Code {
            id: 3,
            bytes: 6 << 20,
        };
        let service = register(InstanceRole::Service, shared);
        let window = register(InstanceRole::Window(1), shared);
        assert_eq!(
            listed(),
            [
                (InstanceRole::Service, 6 << 20),
                (InstanceRole::Window(1), 0)
            ]
        );
        // The service stops: the window's instance counts the code now.
        drop(service);
        assert_eq!(listed(), [(InstanceRole::Window(1), 6 << 20)]);
        drop(window);
    }
}
