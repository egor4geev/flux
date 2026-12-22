use std::sync::{Condvar, Mutex};

use crate::services::host::timers::Schedule;

/// The timers and the thread that fires them.
pub(in crate::services::host::timers) struct Scheduler {
    pub(in crate::services::host::timers) schedule: Mutex<Schedule>,
    /// Wakes the thread: a timer added or cancelled, the plugin stopped.
    pub(in crate::services::host::timers) wake: Condvar,
}
