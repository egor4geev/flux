//! The plugins' part of the memory report: each running instance's memory and compiled code.

use flux_plugin::memory::PluginMemory;
use flux_plugin::runtime::InstanceRole;

use super::{MemoryReport, megabytes};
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
fn code_label(bytes: usize) -> String {
    if bytes == 0 {
        "—".into()
    } else {
        megabytes(bytes as u64)
    }
}

impl MemoryReport {
    pub(super) fn plugin_lines(&self, lines: &mut Vec<String>) {
        let memory: usize = self.plugins.iter().map(|plugin| plugin.memory).sum();
        let code: usize = self.plugins.iter().map(|plugin| plugin.code).sum();
        lines.push(trf(
            "Plugins: {0}, memory {1}, code {2}",
            &[
                &self.plugins.len(),
                &megabytes(memory as u64),
                &megabytes(code as u64),
            ],
        ));
        let mut plugins: Vec<&PluginMemory> = self.plugins.iter().collect();
        plugins.sort_by_key(|plugin| std::cmp::Reverse(plugin.memory));
        for plugin in plugins {
            lines.push(format!(
                "    {}",
                trf(
                    "{0}: memory {1}, peak {2}, code {3}",
                    &[
                        &plugin_label(plugin),
                        &megabytes(plugin.memory as u64),
                        &megabytes(plugin.peak as u64),
                        &code_label(plugin.code),
                    ],
                )
            ));
        }
    }
}
