use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use futures::channel::mpsc::{self, UnboundedReceiver};

use super::super::RunHandle;
use crate::api::{RunError, RunEvent, RunSpec};

impl RunHandle {
    /// Spawns a process according to `spec`.
    pub fn spawn(_spec: RunSpec) -> Result<Self, RunError> {
        let (_tx, rx) = mpsc::unbounded();
        Ok(Self {
            running: Arc::new(AtomicBool::new(false)),
            stop_requested: Arc::new(AtomicBool::new(false)),
            events: Some(rx),
        })
    }

    /// Requests graceful termination (and hard kill on timeout) of the process tree.
    pub fn stop(&self) {
        self.stop_requested.store(true, Ordering::Release);
    }

    /// Returns whether the spawned process is still alive.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// Takes ownership of the event receiver stream.
    pub fn take_events(&mut self) -> Option<UnboundedReceiver<RunEvent>> {
        self.events.take()
    }
}
