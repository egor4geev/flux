use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Instant;

use crate::api::events::Event;
use crate::runtime::EventSender;
use crate::services::host::timers::{Schedule, Scheduler};

impl Scheduler {
    /// The scheduler and its thread; none if the thread can't start.
    pub(in crate::services::host::timers) fn start(events: EventSender) -> Option<Arc<Scheduler>> {
        let scheduler = Arc::new(Scheduler {
            schedule: Mutex::new(Schedule::default()),
            wake: Condvar::new(),
        });
        let shared = scheduler.clone();
        thread::Builder::new()
            .name("plugin timers".into())
            .spawn(move || shared.run(&events))
            .ok()?;
        Some(scheduler)
    }

    /// Fires the timers that are due, then sleeps until the next one (or a change), until the
    /// plugin stops or its queue is gone.
    fn run(&self, events: &EventSender) {
        let mut schedule = self.schedule.lock().unwrap();
        loop {
            if schedule.stopped {
                return;
            }
            let now = Instant::now();
            let mut due: Vec<(Instant, u64)> = schedule
                .timers
                .iter()
                .filter(|(_, timer)| timer.due <= now)
                .map(|(id, timer)| (timer.due, *id))
                .collect();
            if due.is_empty() {
                let next = schedule.timers.values().map(|timer| timer.due).min();
                schedule = match next {
                    Some(next) => {
                        self.wake
                            .wait_timeout(schedule, next.saturating_duration_since(now))
                            .unwrap()
                            .0
                    }
                    None => self.wake.wait(schedule).unwrap(),
                };
                continue;
            }
            due.sort();
            for (_, id) in &due {
                let periodic = schedule.timers.get_mut(id).and_then(|timer| {
                    let every = timer.every?;
                    // The next tick; one that is late already is skipped.
                    timer.due = (timer.due + every).max(now + every / 2);
                    Some(())
                });
                if periodic.is_none() {
                    schedule.timers.remove(id);
                }
            }
            drop(schedule);
            for (_, id) in due {
                if !events.send(Event::Timer(id)) {
                    return;
                }
            }
            schedule = self.schedule.lock().unwrap();
        }
    }
}
