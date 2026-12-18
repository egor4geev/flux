use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::log::{Level, PluginLog};
use crate::services::host::plugin_output::LogSignal;

pub(in crate::services::host::plugin_output) struct StreamInner {
    pub(in crate::services::host::plugin_output) level: Level,
    pub(in crate::services::host::plugin_output) log: PluginLog,
    pub(in crate::services::host::plugin_output) signal: Arc<LogSignal>,
    /// The bytes after the last newline.
    pub(in crate::services::host::plugin_output) partial: Mutex<Vec<u8>>,
    pub(in crate::services::host::plugin_output) recent: Mutex<VecDeque<String>>,
}
