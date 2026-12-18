//! The app-servers still running, ended all at once when Flux quits.

use std::sync::{Arc, Mutex, Weak};

use crate::services::process::{AppServerProcess, lock};

/// The app-servers this Flux runs, to end with it ([`end_all`]).
pub(in crate::services::process) static LIVE: Mutex<Vec<Weak<AppServerProcess>>> =
    Mutex::new(Vec::new());

/// Ends every app-server still running, with whatever each started (Flux is quitting). Without it
/// they'd close on their own once Flux's end of the pipe goes — but the processes they started in
/// the meantime (the plugin catalog's `git fetch`) would outlive them, and macOS keeps an app "open"
/// while a process it started runs.
pub fn end_all() {
    let live: Vec<Arc<AppServerProcess>> = lock(&LIVE)
        .drain(..)
        .filter_map(|process| process.upgrade())
        .collect();
    for process in live {
        process.kill();
    }
}
