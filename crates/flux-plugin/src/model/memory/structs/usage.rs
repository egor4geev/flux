use std::sync::atomic::AtomicUsize;

/// The linear memories of a store: now and at most.
#[derive(Default)]
pub(crate) struct Usage {
    pub(in crate::model::memory) now: AtomicUsize,
    pub(in crate::model::memory) peak: AtomicUsize,
}
