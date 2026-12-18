use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use ureq::Agent;

use crate::host::LogSignal;
use crate::log::PluginLog;
use crate::manifest::Permissions;
use crate::runtime::EventSender;
use crate::services::host::http::Line;

/// A started request on its own thread.
pub(in crate::services::host::http) struct Stream {
    pub(in crate::services::host::http) id: u64,
    pub(in crate::services::host::http) agent: Agent,
    pub(in crate::services::host::http) permissions: Permissions,
    pub(in crate::services::host::http) events: EventSender,
    pub(in crate::services::host::http) log: PluginLog,
    pub(in crate::services::host::http) signal: Arc<LogSignal>,
    pub(in crate::services::host::http) active: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
    pub(in crate::services::host::http) cancel: Arc<AtomicBool>,
    pub(in crate::services::host::http) line: Line,
}
