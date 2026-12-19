use std::time::{Duration, Instant};

use crate::runtime::EventSender;
use crate::services::host::timers::{Scheduler, Timer, Timers};

impl Timers {
    pub(in crate::services::host::timers) fn add(
        &mut self,
        id: u64,
        delay: Duration,
        every: Option<Duration>,
        events: &EventSender,
    ) -> bool {
        let scheduler = match &self.scheduler {
            Some(scheduler) => scheduler.clone(),
            None => match Scheduler::start(events.clone()) {
                Some(scheduler) => self.scheduler.insert(scheduler).clone(),
                None => return false,
            },
        };
        let timer = Timer {
            due: Instant::now() + delay,
            every,
        };
        scheduler.schedule.lock().unwrap().timers.insert(id, timer);
        scheduler.wake.notify_one();
        true
    }

    pub(in crate::services::host::timers) fn cancel(&mut self, id: u64) {
        if let Some(scheduler) = &self.scheduler {
            scheduler.schedule.lock().unwrap().timers.remove(&id);
            scheduler.wake.notify_one();
        }
    }
}

impl Drop for Timers {
    fn drop(&mut self) {
        if let Some(scheduler) = &self.scheduler {
            scheduler.schedule.lock().unwrap().stopped = true;
            scheduler.wake.notify_one();
        }
    }
}
