//! One store of a running plugin.

use std::sync::Arc;

use crate::runtime::InstanceRole;

/// One store of a running plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMemory {
    pub id: Arc<str>,
    /// The plugin's name from its manifest.
    pub name: String,
    pub role: InstanceRole,
    /// The bytes of its linear memories now. They only grow: WebAssembly gives nothing back.
    pub memory: usize,
    /// The most they have been in this store.
    pub peak: usize,
    /// The size of its compiled code in memory (mapped from the cache file, outside Flux's
    /// footprint); 0 when an instance listed before runs the same code, or the plugin has none.
    pub code: usize,
    /// The programs it started (helpers among them) that are still running.
    pub pids: Vec<u32>,
}
