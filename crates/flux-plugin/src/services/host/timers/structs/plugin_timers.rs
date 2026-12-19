use std::sync::Arc;

use crate::services::host::timers::Scheduler;

/// The plugin's timers: stopped when the plugin stops (dropped with its store).
#[derive(Default)]
pub(crate) struct Timers {
    /// Started with the first timer.
    pub(in crate::services::host::timers) scheduler: Option<Arc<Scheduler>>,
}
