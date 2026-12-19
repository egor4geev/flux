use std::time::SystemTime;

/// The version of a plugin a service runs: its manifest, folder and component.
#[derive(PartialEq)]
pub(in crate::plugins::services::plugin_services) struct Version {
    pub(in crate::plugins::services::plugin_services) manifest: flux_plugin::manifest::Manifest,
    pub(in crate::plugins::services::plugin_services) dir: Option<std::path::PathBuf>,
    pub(in crate::plugins::services::plugin_services) component: Option<SystemTime>,
}
