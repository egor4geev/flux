use crate::api::PluginSource;
use crate::locales::Locales;
use crate::manifest::Manifest;
use crate::model::registry::PluginFiles;

/// A plugin Flux knows about.
#[derive(Debug, Clone)]
pub struct PluginEntry {
    pub manifest: Manifest,
    pub files: PluginFiles,
    pub source: PluginSource,
    pub locales: Locales,
    /// Why it can't run: an API version Flux doesn't have, a missing component. Such a plugin is
    /// listed, but can't be turned on.
    pub problem: Option<String>,
}
