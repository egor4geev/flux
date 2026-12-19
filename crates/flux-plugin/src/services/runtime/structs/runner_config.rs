use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use futures::channel::mpsc::UnboundedSender;

use crate::api::{InstanceRole, PluginMessage};
use crate::log::PluginLog;
use crate::registry::PluginEntry;
use crate::services::runtime::EventSender;

/// What a store is made from: kept to make a new one when the project root changes.
pub(in crate::services::runtime) struct RunnerConfig {
    pub(in crate::services::runtime) entry: Arc<PluginEntry>,
    pub(in crate::services::runtime) role: InstanceRole,
    pub(in crate::services::runtime) language: String,
    pub(in crate::services::runtime) messages: UnboundedSender<PluginMessage>,
    pub(in crate::services::runtime) events: EventSender,
    pub(in crate::services::runtime) log: PluginLog,
    pub(in crate::services::runtime) cancel: Arc<AtomicBool>,
}
