use std::collections::HashMap;

use crate::services::host::timers::Timer;

#[derive(Default)]
pub(in crate::services::host::timers) struct Schedule {
    pub(in crate::services::host::timers) timers: HashMap<u64, Timer>,
    pub(in crate::services::host::timers) stopped: bool,
}
