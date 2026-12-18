use std::time::{Duration, Instant};

/// When the call in progress began, and its limit: the call's own time is the time since then
/// less what it waited for inside the API (`HostState::waited`).
pub(in crate::services::runtime) struct CallClock {
    pub(in crate::services::runtime) started: Instant,
    pub(in crate::services::runtime) limit: Duration,
}
