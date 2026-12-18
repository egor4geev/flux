use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use futures::channel::mpsc::UnboundedSender;

use crate::runtime::PluginMessage;

/// Tells the window that the plugin's log has new lines: at most once per [`LOGGED_EVERY`]; a
/// burst in between is told when the call ends ([`LogSignal::flush`]).
pub(crate) struct LogSignal {
    pub(in crate::services::host::plugin_output) plugin: Arc<str>,
    pub(in crate::services::host::plugin_output) messages: UnboundedSender<PluginMessage>,
    pub(in crate::services::host::plugin_output) last: Mutex<Option<Instant>>,
    pub(in crate::services::host::plugin_output) pending: AtomicBool,
}
