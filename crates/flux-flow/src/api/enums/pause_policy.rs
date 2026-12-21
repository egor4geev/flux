use serde::{Deserialize, Serialize};

use crate::api::implementations::defaults::default_pause_wait_secs;

/// Policy for incoming events when a workflow cannot run immediately (quota reserve reached,
/// region blocked, battery/thermal throttling, quiet hours, or concurrency limit).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PausePolicy {
    /// Coalesce by context key and keep on encrypted disk; drain in FIFO order when resumed.
    /// Default for Yandex Tracker and Autopilot tasks.
    #[default]
    QueueAndRun,
    /// Wait while still fresh; if the pause lasts longer than `max_wait_secs`, move the item to
    /// the digest in the Pulse / bot with a manual "Process" button instead of firing stale replies.
    /// Default for Telegram chat triggers.
    WaitUntilStaleThenDigest {
        #[serde(default = "default_pause_wait_secs")]
        max_wait_secs: u64,
    },
    /// Drop events while paused and simply continue on the next fresh event after recovery.
    /// Default for scheduled / timer triggers.
    DropWhilePaused,
}
