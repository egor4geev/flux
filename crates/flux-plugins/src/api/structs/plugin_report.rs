/// A plugin a report is about: what its Report an Issue needs.
#[derive(Debug, Clone, Default)]
pub struct PluginReport {
    pub id: String,
    /// Its name in English (the report is read on GitHub).
    pub name: String,
    pub version: String,
    /// The manifest's `repository`.
    pub repository: Option<String>,
    /// Shipped inside Flux: its problems are Flux's.
    pub bundled: bool,
}
