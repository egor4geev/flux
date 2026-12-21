use std::sync::Arc;
use std::sync::atomic::Ordering;

use wasmtime::{ResourceLimiter, StoreLimits};

use crate::model::memory::{CountingLimits, Usage};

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
}
