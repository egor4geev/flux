//! Pause queue with context coalescing, mid-run checkpoints, staleness expiry into the manual
//! digest, and non-burst FIFO draining (author decision 2026-12-07).
//!
//! When a flow cannot run immediately (quota reserve reached, region blocked, battery/thermal
//! throttling, quiet hours, concurrency cap, or same-context in-flight lock):
//! - [`PausePolicy::DropWhilePaused`] drops fresh timer events (mid-run checkpoints with prior
//!   side effects are never dropped).
//! - [`PausePolicy::QueueAndRun`] and [`PausePolicy::WaitUntilStaleThenDigest`] store one entry
//!   per `(flow_id, coalesce_key)` inside the encrypted state vault. Subsequent events for the
//!   same chat/task update the existing entry only if newer (`created_at_unix >= existing`),
//!   preserving the newest payload and trigger metadata.
//! - Mid-run pauses save a [`PausedCheckpoint`] so resuming continues from the paused node without
//!   re-executing upstream side effects.
//! - Entries under [`PausePolicy::WaitUntilStaleThenDigest`] whose latest event is older than
//!   `max_wait_secs` are swept out of the queue into the manual [`DigestEntry`] list so Flux never
//!   fires stale automated replies hours later.
//! - When `max_per_flow` is reached, the evicted oldest entry is returned to the caller so the
//!   engine moves it to the digest instead of silently losing work.
//!
//! [`PausePolicy::DropWhilePaused`]: crate::PausePolicy::DropWhilePaused
//! [`PausePolicy::QueueAndRun`]: crate::PausePolicy::QueueAndRun
//! [`PausePolicy::WaitUntilStaleThenDigest`]: crate::PausePolicy::WaitUntilStaleThenDigest

/// The enums, one per file.
mod enums {
    pub(super) mod enqueue_result;
}
/// The structs, one per file.
mod structs {
    pub(super) mod paused_checkpoint;
    pub(super) mod paused_queue;
}
/// The code: the methods of the queue (named as its file) and the retry time of a pause reason.
mod implementations {
    pub(super) mod paused_queue;
    pub(super) mod retry_hints;
}

pub use crate::api::{DigestEntry, QueuedEvent};
pub use enums::enqueue_result::EnqueueResult;
pub use implementations::paused_queue::{
    DEFAULT_MAX_DIGEST_ENTRIES, DEFAULT_MAX_QUEUE_PER_FLOW, STALE_RETRY_BACKOFF_SECS,
};
pub use implementations::retry_hints::retry_hint_of;
pub use structs::paused_checkpoint::PausedCheckpoint;
pub use structs::paused_queue::PausedQueue;
