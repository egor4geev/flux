use std::time::{SystemTime, UNIX_EPOCH};

use crate::api::{Clock, SystemClock};

impl Clock for SystemClock {
    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}
