use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::model::memory::{Code, Pids, Registered, Registration, Usage, registry};
use crate::runtime::InstanceRole;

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
    use crate::model::memory::snapshot;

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
