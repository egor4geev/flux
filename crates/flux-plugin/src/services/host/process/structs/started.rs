use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

/// A started program.
pub(in crate::services::host::process) struct Started {
    /// Its process group: the program's pid.
    pub(in crate::services::host::process) group: i32,
    /// Its input, written by a thread of its own; none once closed.
    pub(in crate::services::host::process) input: Option<Sender<Vec<u8>>>,
    /// Set once the program has ended (and was reaped): its group isn't signalled any more.
    pub(in crate::services::host::process) ended: Arc<AtomicBool>,
}
