//! `process`: programs on this Mac, as the manifest's `processes` permission allows (by name, or
//! any). They run with the environment of the user's login shell — what a terminal gets, its `PATH`
//! above all: an app started from the Dock has a bare one — read once per Flux process
//! ([`login_env`]), in the project root by default. `run` waits on the plugin's thread (the wait
//! doesn't count toward its time limit); `spawn`'s reader threads post `process-output` and
//! `process-exited` events into the plugin's queue. Each program has a process group of its own,
//! so ending it ends what it started too; the plugin's programs end when it stops ([`Processes`]).

/// The structs, one per file.
mod structs {
    pub(super) mod capture;
    pub(super) mod processes;
    pub(super) mod started;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod capture;
    pub(super) mod host_state;
    pub(super) mod login_environment;
    pub(super) mod process_host;
    pub(super) mod processes;
    pub(super) mod program_lookup;
    pub(super) mod program_runs;
}

pub use implementations::login_environment::login_env;
pub(crate) use structs::processes::Processes;

use implementations::host_state::MAX_OUTPUT;
use implementations::login_environment::DEFAULT_PATH;
use implementations::process_host::PROGRESS_AFTER;
use implementations::program_lookup::find_program;
use implementations::program_runs::terminate;
use implementations::program_runs::{
    CHUNK, exit_code, forward, no_program, seconds, shown, wait_drained,
};
use structs::capture::Capture;
use structs::started::Started;
