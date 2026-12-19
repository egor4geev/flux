use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};

use crate::services::runtime::Call;

/// A running plugin. Dropping it stops the plugin like [`Instance::stop`].
pub struct Instance {
    pub(in crate::services::runtime) id: Arc<str>,
    pub(in crate::services::runtime) calls: Sender<Call>,
    /// Set when the instance is stopped: a search in progress gives up.
    pub(in crate::services::runtime) cancel: Arc<AtomicBool>,
    /// Disconnected when the plugin's thread has ended ([`Instance::stop_and_wait`]).
    pub(in crate::services::runtime) ended: std::sync::Mutex<Receiver<()>>,
}
