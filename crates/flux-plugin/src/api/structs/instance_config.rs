//! What an instance starts with.

use std::path::PathBuf;
use std::sync::Arc;

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value};

use crate::api::{InstanceRole, PluginMessage};
use crate::log::PluginLog;
use crate::registry::PluginEntry;

/// What an instance starts with.
pub struct InstanceConfig {
    pub entry: Arc<PluginEntry>,
    /// A window's instance or the service (API 0.5).
    pub role: InstanceRole,
    /// The window's project root: the plugin searches it, and reads or writes its files as its
    /// permissions say.
    pub project_root: Option<PathBuf>,
    /// The interface language: "en", "ru".
    pub language: String,
    /// The plugin's settings: the user's values over the manifest's defaults.
    pub settings: Map<String, Value>,
    /// Where the instance's messages go.
    pub messages: UnboundedSender<PluginMessage>,
    pub log: PluginLog,
}
