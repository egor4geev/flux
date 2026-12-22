use crate::api::QueuedEvent;

/// Result of attempting to enqueue an event on pause.
#[derive(Debug, Clone, PartialEq)]
pub enum EnqueueResult {
    Queued {
        coalesced_count: u32,
        /// If the per-flow cap was exceeded, the oldest entry that was evicted (caller moves it
        /// to the digest rather than silently dropping it).
        evicted: Option<Box<QueuedEvent>>,
    },
    Dropped,
}
