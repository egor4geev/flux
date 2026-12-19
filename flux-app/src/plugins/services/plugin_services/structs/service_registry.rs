use std::collections::HashMap;
use std::sync::Arc;

use flux_plugin::runtime::PluginMessage;
use futures::channel::mpsc::UnboundedSender;
use gpui::{Task, WeakEntity};

use crate::plugins::PluginStore;
use crate::plugins::services::plugin_services::Service;

/// The owner of the services.
pub struct PluginServices {
    pub(in crate::plugins::services::plugin_services) services: HashMap<Arc<str>, Service>,
    pub(in crate::plugins::services::plugin_services) messages: UnboundedSender<PluginMessage>,
    /// The services' notifications: the window's store that has each.
    pub(in crate::plugins::services::plugin_services) notifications:
        HashMap<(Arc<str>, u64), WeakEntity<PluginStore>>,
    pub(in crate::plugins::services::plugin_services) _pump: Task<()>,
    pub(in crate::plugins::services::plugin_services) _quit: gpui::Subscription,
}
