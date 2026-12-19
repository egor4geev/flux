use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use ureq::Agent;

/// The plugin's started requests (and its client, made on the first request): cancelled when the
/// plugin stops — dropped with its store.
#[derive(Default)]
pub(crate) struct Requests {
    pub(in crate::services::host::http) agent: Option<Agent>,
    /// The cancel flags of the started requests that haven't ended, by id.
    pub(in crate::services::host::http) active: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
}
