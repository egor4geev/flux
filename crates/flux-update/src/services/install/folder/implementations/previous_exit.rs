use std::time::{Duration, Instant};

use crate::services::install::folder::{Ended, log, remove_leftovers};
use crate::services::install::{Helper, current_bundle};

/// The environment variable of a Flux started by its update: the process id of the Flux it
/// replaces, to wait for.
pub const WAIT_PID: &str = "FLUX_UPDATE_WAIT_PID";

/// How long the new Flux waits for the old one to exit before ending it. The old Flux starts the
/// new one as gpui shuts down, past its quit questions and with its session saved: all it has left
/// is giving its language servers a moment and exiting, well under a second. 20 s leave room for a
/// slow disk or an antivirus looking at the exit; a Flux still there after them hangs. (0.6.2
/// waited two minutes with no window, then handed its launch to the old Flux if it still ran.)
const WAIT: Duration = Duration::from_secs(20);

/// How long an ended process may take to be gone (`TerminateProcess` returns before).
const ENDING: Duration = Duration::from_secs(3);

/// How often the new Flux looks at the old one.
const POLL: Duration = Duration::from_millis(50);

/// The end of an update, first thing in `main` (see the module): with [`WAIT_PID`] — this Flux
/// was started by its update — waits up to 20 s (`WAIT`) for the previous one to exit and ends it
/// if it doesn't; then deletes the previous version's files. Logs each step to `update.log` (Flux's
/// own log starts after it). Returns whether this Flux was started by its update; does nothing
/// outside Windows.
///
/// # Safety
///
/// Removes [`WAIT_PID`] from the environment (Flux's terminals and programs mustn't inherit it):
/// call it before any other thread runs.
pub unsafe fn finish() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let helper = Helper::user();
    let mut updated = false;
    if let Some(pid) = std::env::var_os(WAIT_PID) {
        // SAFETY: the caller's promise — no other thread yet.
        unsafe { std::env::remove_var(WAIT_PID) };
        updated = true;
        match pid.to_str().and_then(|pid| pid.parse::<u32>().ok()) {
            Some(pid) => {
                log(
                    &helper,
                    &format!(
                        "Flux {} (pid {}) started by the update of pid {pid}: waiting for it to exit",
                        crate::current_version(),
                        std::process::id()
                    ),
                );
                let ended = wait_for_exit(
                    || previous_running(pid),
                    || flux_platform::process::terminate(pid),
                    WAIT,
                    POLL,
                );
                log(&helper, &ended.line(pid));
            }
            None => log(
                &helper,
                &format!("started by an update with {WAIT_PID}={pid:?}: not a process id"),
            ),
        }
    }
    let Some(folder) = current_bundle() else {
        return updated;
    };
    for failed in remove_leftovers(&folder) {
        log(&helper, &format!("left for the next start: {failed}"));
    }
    updated
}

/// Whether the process `pid` is still the Flux an update replaced: it runs and started before this
/// one — Windows gives the ids of ended processes to new ones, which start later.
fn previous_running(pid: u32) -> bool {
    use flux_platform::process::alive;
    #[cfg(windows)]
    {
        use flux_platform::process::started;
        alive(pid)
            && match (started(pid), started(std::process::id())) {
                (Some(previous), Some(this)) => previous <= this,
                _ => true,
            }
    }
    #[cfg(not(windows))]
    alive(pid)
}

/// Waits up to `wait` while `running` says the previous Flux runs, looking every `poll`; ends it
/// with `terminate` if it still does, then waits up to [`ENDING`] for it to be gone.
pub(crate) fn wait_for_exit(
    running: impl Fn() -> bool,
    terminate: impl FnOnce() -> bool,
    wait: Duration,
    poll: Duration,
) -> Ended {
    let start = Instant::now();
    while running() {
        if start.elapsed() >= wait {
            let after = start.elapsed();
            if !terminate() {
                return Ended::Running(after);
            }
            let ending = Instant::now();
            while running() {
                if ending.elapsed() >= ENDING {
                    return Ended::Running(after);
                }
                std::thread::sleep(poll);
            }
            return Ended::Terminated(after);
        }
        std::thread::sleep(poll);
    }
    Ended::Exited(start.elapsed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_previous_flux_then_ends_it() {
        use std::cell::Cell;
        let poll = Duration::from_millis(1);
        // Gone after a few looks.
        let looks = Cell::new(0);
        let ended = wait_for_exit(
            || {
                looks.set(looks.get() + 1);
                looks.get() < 4
            },
            || panic!("ended a Flux that exited"),
            Duration::from_secs(10),
            poll,
        );
        assert!(matches!(ended, Ended::Exited(after) if after < Duration::from_secs(10)));
        // Still there after the wait: ended, then gone.
        let ended_it = Cell::new(false);
        let ended = wait_for_exit(
            || !ended_it.get(),
            || {
                ended_it.set(true);
                true
            },
            Duration::from_millis(20),
            poll,
        );
        assert!(ended_it.get());
        assert!(matches!(ended, Ended::Terminated(after) if after >= Duration::from_millis(20)));
        // Can't be ended.
        let ended = wait_for_exit(|| true, || false, Duration::from_millis(20), poll);
        assert!(matches!(ended, Ended::Running(_)));
    }
}
