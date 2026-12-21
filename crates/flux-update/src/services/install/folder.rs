//! Installing an update on Windows (part 10.9), where Flux is a folder: `Flux.exe` and its files,
//! in `%LOCALAPPDATA%\Programs\Flux` (the installer) or wherever its zip was unpacked.
//!
//! 1. [`prepare`]: the archive (a zip with the files at its root) is unpacked next to it by
//!    Windows' own `tar.exe` and must hold `Flux.exe`. Its signature was checked by the download.
//! 2. [`install`], as Flux quits: the new files are copied into a hidden folder inside Flux's
//!    (`.flux-new-<pid>`, so that the rest are renames on one volume); then every file in the way is
//!    renamed aside into `.flux-old-<pid>` — Windows lets the files of a running program be renamed,
//!    not overwritten or deleted — and the new one renamed into its place. A failure renames
//!    everything back. Then the new `Flux.exe` starts with [`WAIT_PID`] (the old one, if the swap
//!    failed), detached from the quitting Flux and allowed to take the foreground from it
//!    (`flux_platform::process::spawn_detached`): the projects reopen as on any start.
//! 3. [`finish`], first thing in the new Flux: it waits for the previous process to exit (its
//!    session saved, its log closed) — 20 s at most (`WAIT`), then ends it: a Flux still running
//!    would take the new one's launch (`second_launch` in Flux) and no window would open — and
//!    deletes the `.flux-old-*` and `.flux-new-*` folders. Flux then brings its window to the front.
//!
//! No helper process, unlike macOS: the swap needs nothing but renames. Every step is logged to
//! `update.log` in Flux's logs folder, by both processes ([`log_line`] after [`finish`]).

/// The enums, one per file.
mod enums {
    pub(super) mod ended;
}
/// The code: how the previous Flux was gone, unpacking the update, swapping the files, waiting for
/// the previous Flux, the update's log.
mod implementations {
    mod ended;
    pub(super) mod file_swap;
    pub(super) mod previous_exit;
    pub(super) mod unpacking;
    pub(super) mod update_log;
}

pub(crate) use enums::ended::Ended;
pub use implementations::file_swap::install;
pub(crate) use implementations::file_swap::remove_leftovers;
pub use implementations::previous_exit::{WAIT_PID, finish};
pub use implementations::unpacking::{EXE, folder_of, prepare};
use implementations::update_log::log;
pub use implementations::update_log::log_line;
