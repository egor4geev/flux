use std::time::Instant;

use crate::services::runtime::{CallClock, call_limit};

impl CallClock {
    pub(in crate::services::runtime) fn new(plugin: &str) -> Self {
        CallClock {
            started: Instant::now(),
            limit: call_limit(plugin),
        }
    }
}
