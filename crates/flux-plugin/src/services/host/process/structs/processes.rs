use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::services::host::process::Started;

/// The plugin's started programs, by id: ended when the plugin stops (the store goes) or the
/// project root changes (a new store).
#[derive(Default)]
pub(crate) struct Processes {
    pub(in crate::services::host::process) running: Arc<Mutex<HashMap<u64, Started>>>,
}
