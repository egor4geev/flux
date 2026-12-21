use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};

use crate::services::voice::output::Queue;

/// What the device's thread and the player's share.
pub(crate) struct Shared {
    pub(in crate::services::voice::output) queue: Mutex<Queue>,
    /// Where the voice is — the sample the device plays now (f64 bits).
    pub(in crate::services::voice::output) position: AtomicU64,
    /// The fade out of a stop is over: the device plays silence.
    pub(in crate::services::voice::output) stopped: AtomicBool,
    /// The queue ran dry.
    pub(in crate::services::voice::output) starved: AtomicBool,
    /// The device failed or went away.
    pub(in crate::services::voice::output) failed: AtomicBool,
    /// The player's volume, 0.0–1.0 (f32 bits).
    pub(in crate::services::voice::output) volume: AtomicU32,
}
