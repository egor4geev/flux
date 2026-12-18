//! The `timers` interface.

use std::time::Duration;

use crate::api::bindings::flux::plugin::timers;
use crate::log::Level;
use crate::runtime::State;

/// The shortest period of `every`.
const MIN_PERIOD: Duration = Duration::from_millis(100);

impl timers::Host for State {
    fn after(&mut self, ms: u32) -> u64 {
        let id = self.host.next_id();
        let events = self.host.events.clone();
        if !self
            .host
            .timers
            .add(id, Duration::from_millis(ms.into()), None, &events)
        {
            self.host
                .log
                .write(Level::Error, "Couldn't start the timers' thread");
        }
        id
    }

    fn every(&mut self, ms: u32) -> u64 {
        let id = self.host.next_id();
        let period = Duration::from_millis(ms.into()).max(MIN_PERIOD);
        let events = self.host.events.clone();
        if !self.host.timers.add(id, period, Some(period), &events) {
            self.host
                .log
                .write(Level::Error, "Couldn't start the timers' thread");
        }
        id
    }

    fn cancel(&mut self, timer: u64) {
        self.host.timers.cancel(timer);
    }
}
