//! Where a plugin comes from: bundled, installed or under development.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginSource {
    /// Shipped inside Flux.
    Bundled,
    /// Installed from a file (later also from the catalog).
    Installed,
    /// A folder of the author's: rebuilt and reloaded when it changes.
    Dev,
}
