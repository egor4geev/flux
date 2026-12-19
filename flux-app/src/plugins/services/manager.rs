//! Log file availability and scenario inputs for the plugin manager.

#[cfg(feature = "scenario")]
use crate::plugins::model::manager::Shown;
#[cfg(feature = "scenario")]
use flux_plugin::log::Level;
use std::path::PathBuf;

/// Checks the log file on the window thread while building the toolbar.
pub(in crate::plugins) fn existing_log(path: Option<PathBuf>) -> Option<PathBuf> {
    path.filter(|path| path.exists())
}

/// Reads the scenario's installation path on the window thread.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn scenario_install_path() -> Option<PathBuf> {
    std::env::var_os("FLUX_SCENARIO_INSTALL_PATH").map(PathBuf::from)
}

/// Reads the scenario's plugin, page and tab on the window thread at startup.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn scenario_options() -> [Result<String, std::env::VarError>; 3] {
    [
        std::env::var("FLUX_SCENARIO_PLUGIN"),
        std::env::var("FLUX_SCENARIO_PLUGINS_PAGE"),
        std::env::var("FLUX_SCENARIO_PLUGIN_TAB"),
    ]
}

/// Writes the scenario's sample lines on the window thread at startup.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn sample_log(plugin: &Shown) {
    for index in 0..40 {
        let level = [Level::Info, Level::Debug, Level::Warn, Level::Info][index % 4];
        plugin
            .log
            .write(level, &format!("line {index}: scanned 12 files"));
    }
    plugin.log.write(
        Level::Error,
        "panicked at src/lib.rs:42: index out of bounds",
    );
}
