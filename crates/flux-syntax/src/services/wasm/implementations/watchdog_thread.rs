use std::sync::Weak;
use std::time::Instant;

use crate::services::wasm::{WAKE, WATCHDOG};

/// The watchdog's thread: sleeps while nothing is parsed, otherwise wakes at the nearest deadline.
pub(in crate::services::wasm) fn watch() {
    let mut watchdog = WATCHDOG.lock().unwrap();
    loop {
        let now = Instant::now();
        let mut overdue = Vec::new();
        watchdog.running.retain(|running| {
            if running.deadline <= now {
                overdue.push(running.language.clone());
                false
            } else {
                true
            }
        });
        for language in overdue.iter().filter_map(Weak::upgrade) {
            language.mark_hung();
            eprintln!(
                "flux: the {} grammar (plugin {}) stopped responding; it is no longer parsed",
                language.name(),
                language.owner()
            );
        }
        let next = watchdog
            .running
            .iter()
            .map(|running| running.deadline)
            .min();
        watchdog = match next {
            None => WAKE.wait(watchdog).unwrap(),
            Some(deadline) => {
                let wait = deadline.saturating_duration_since(Instant::now());
                WAKE.wait_timeout(watchdog, wait).unwrap().0
            }
        };
    }
}
