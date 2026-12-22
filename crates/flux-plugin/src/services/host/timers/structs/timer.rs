use std::time::{Duration, Instant};

pub(in crate::services::host::timers) struct Timer {
    pub(in crate::services::host::timers) due: Instant,
    /// A periodic timer's period.
    pub(in crate::services::host::timers) every: Option<Duration>,
}
