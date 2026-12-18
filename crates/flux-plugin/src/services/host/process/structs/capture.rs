use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

/// One of `run`'s pipes, read to its end by a thread of its own.
pub(in crate::services::host::process) struct Capture {
    pub(in crate::services::host::process) output: Arc<Mutex<(Vec<u8>, bool)>>,
    pub(in crate::services::host::process) done: Option<Receiver<()>>,
}
