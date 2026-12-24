//! Processes started from Flux that outlive it.
//!
//! macOS counts every process Flux starts, and everything those start in turn, as part of Flux (its
//! coalition): a daemon a command in a Flux terminal left behind — a container VM manager started by
//! `docker`, a build daemon, `nohup … &` — keeps Flux "open" in the Dock after Flux itself has quit,
//! until that process ends (LaunchServices reports the app as "exited with subordinates"). Before
//! quitting Flux names such processes and offers to terminate them.
//!
//! Only processes that have already left their parent (adopted by launchd) are counted: Flux's own
//! helpers (language servers, Claude, plugins) and the commands of open terminals end with Flux.

/// The structs, one per file.
mod structs {
    #[cfg(target_os = "macos")]
    pub(super) mod coalition_info;
    pub(super) mod leftover;
}
/// The code: finding and terminating the processes left behind, the kernel's facts about a
/// process.
mod implementations {
    pub(super) mod detached_processes;
    #[cfg(target_os = "macos")]
    pub(super) mod process_facts;
}

pub use implementations::detached_processes::detached;
pub use implementations::detached_processes::terminate;
#[cfg(target_os = "macos")]
pub use implementations::process_facts::started;
#[cfg(target_os = "macos")]
use implementations::process_facts::{all_pids, coalition_of, info};
#[cfg(target_os = "macos")]
use structs::coalition_info::CoalitionInfo;
pub use structs::leftover::Leftover;
