use std::collections::HashMap;
use std::sync::Arc;

use flux_lsp::config::ServerConfig;
use flux_plugin::registry::PluginEntry;

/// The contributions in place.
#[derive(Default)]
pub struct Contributions {
    /// The plugins whose contributions are in place, in order.
    pub(in crate::base::model::contributions) plugins: Vec<Arc<PluginEntry>>,
    /// The language servers of those plugins, with the files they serve.
    pub(in crate::base::model::contributions) servers: Vec<ServerConfig>,
    /// The plugin that brings each language server, by the server's name.
    pub(in crate::base::model::contributions) server_plugins: HashMap<String, String>,
    /// Language id → the id language servers know it by.
    pub(in crate::base::model::contributions) lsp_ids: HashMap<String, String>,
    /// What went wrong reading a plugin's contributions, by plugin id.
    pub(in crate::base::model::contributions) problems: HashMap<String, Vec<String>>,
    /// Bumps on every change.
    pub(in crate::base::model::contributions) generation: u64,
}
