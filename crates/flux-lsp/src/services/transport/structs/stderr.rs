use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

/// The server's stderr: the last lines are kept for the exit reason (and logged with
/// `FLUX_LSP_LOG`); `closed` is set at the end of the stream. Reading keeps the pipe from filling up
/// and blocking the server.
pub(crate) struct Stderr {
    pub lines: Mutex<VecDeque<String>>,
    pub closed: AtomicBool,
}
