use std::sync::{Arc, atomic::AtomicBool};

use futures::channel::mpsc::UnboundedReceiver;

use crate::api::RunEvent;

/// Active handle to a spawned run process with stop and event streaming.
pub struct RunHandle {
    pub(in crate::services::runner) running: Arc<AtomicBool>,
    pub(in crate::services::runner) stop_requested: Arc<AtomicBool>,
    pub(in crate::services::runner) events: Option<UnboundedReceiver<RunEvent>>,
}
