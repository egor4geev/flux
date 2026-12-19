//! `timers`: `timer` events after a delay or periodically, posted into the plugin's queue by a
//! thread of the plugin's own, started with its first timer (a periodic tick still waiting in the
//! queue isn't added again: the runtime coalesces it). A periodic timer that falls behind skips the
//! ticks it missed. The timers stop when the plugin does ([`Timers`]).

/// The structs, one per file.
mod structs {
    pub(super) mod plugin_timers;
    pub(super) mod schedule;
    pub(super) mod scheduler;
    pub(super) mod timer;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod plugin_timers;
    pub(super) mod scheduler;
    pub(super) mod timers_host;
}

pub(crate) use structs::plugin_timers::Timers;

use structs::schedule::Schedule;
use structs::scheduler::Scheduler;
use structs::timer::Timer;
