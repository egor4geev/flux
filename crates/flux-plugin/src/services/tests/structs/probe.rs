use futures::channel::mpsc::UnboundedReceiver;

use crate::log::PluginLog;
use crate::runtime::Instance;

/// A running probe and its messages.
pub(in crate::services::tests) struct Probe {
    pub(in crate::services::tests) instance: Instance,
    pub(in crate::services::tests) messages: UnboundedReceiver<crate::runtime::PluginMessage>,
    pub(in crate::services::tests) log: PluginLog,
}
