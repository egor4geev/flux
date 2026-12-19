use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::model::engine::{FlowEngine, ServiceMailbox};

/// Asynchronous std-thread service wrapper around [`FlowEngine`] with 0% idle CPU.
///
/// The coordinator thread NEVER runs blocking agents or plugin tools synchronously: it only
/// dispatches work to short-lived worker threads and sleeps on a `Condvar` until either a command
/// arrives or [`FlowEngine::next_wake_at`] is reached. As a result, [`Drop`] always returns
/// quickly without freezing the UI thread.
pub struct FlowService {
    pub(in crate::model::engine) engine: Arc<FlowEngine>,
    pub(in crate::model::engine) mailbox: Arc<(Mutex<ServiceMailbox>, Condvar)>,
    pub(in crate::model::engine) thread: Option<JoinHandle<()>>,
}
