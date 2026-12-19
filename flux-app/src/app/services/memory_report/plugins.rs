//! The plugins' part of the memory report: each running instance's memory and compiled code.

use flux_plugin::memory::PluginMemory;
use flux_plugin::runtime::InstanceRole;

use super::megabytes;
use crate::i18n::trf;

/// "FluxGram", "FluxGram (service)".
pub fn plugin_label(plugin: &PluginMemory) -> String {
    match plugin.role {
        InstanceRole::Window(_) => plugin.name.clone(),
        InstanceRole::Service => trf("{0} (service)", &[&plugin.name]),
    }
}

/// The compiled code of a plugin's instance: "—" when it has none of its own — another instance
/// counts the same code (a plugin's instances share it), or the plugin has no code.
pub(in crate::app::services::memory_report) fn code_label(bytes: usize) -> String {
    if bytes == 0 {
        "—".into()
    } else {
        megabytes(bytes as u64)
    }
}
