use std::fs::File;
use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(doc)]
use crate::app::services::log::LOCK;

/// Where this run logs.
pub(in crate::app::services::log) struct Sink {
    pub(in crate::app::services::log) dir: PathBuf,
    /// `flux.log`, or `flux-<pid>.log` for a second Flux.
    pub(in crate::app::services::log) path: PathBuf,
    /// "flux" / "flux-<pid>": the files it moves on from are `<stem>.1.log`…
    pub(in crate::app::services::log) stem: String,
    pub(in crate::app::services::log) keep: usize,
    pub(in crate::app::services::log) file: Mutex<File>,
    /// fd 2 points at the log: stderr went nowhere.
    pub(in crate::app::services::log) stderr: bool,
    /// The records also go to stderr: someone reads it (a terminal, a file, a pipe).
    pub(in crate::app::services::log) echo: bool,
    /// The lock on [`LOCK`] of the Flux that owns `flux.log`, held while it runs; `None` for a
    /// second Flux.
    pub(in crate::app::services::log) lock: Option<File>,
}
