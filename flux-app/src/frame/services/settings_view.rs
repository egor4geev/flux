//! Language server checks and changes, their directory and the scenario's initial section.

use std::sync::atomic::AtomicBool;

use flux_lsp::config::ServerConfig;
use flux_lsp::install::{self, Source};
use flux_platform::paths::tilde;
use futures::channel::mpsc;

use crate::frame::model::settings_view::Operation;
#[cfg(feature = "scenario")]
use crate::frame::model::settings_view::{Section, parse_section};

/// A server's name, where it comes from and whether it can be installed.
type ServerCheck = (String, (Source, Result<(), String>));

/// Checks files and server availability on the background executor.
pub(in crate::frame) fn check_servers(configs: &[ServerConfig]) -> Vec<ServerCheck> {
    configs
        .iter()
        .map(|config| {
            let found = (install::source(config), install::check(config));
            (config.name.clone(), found)
        })
        .collect::<Vec<_>>()
}

/// Runs an install, update or deletion in the background, reporting progress to the window.
pub(in crate::frame) fn run_server_job(
    config: ServerConfig,
    what: Operation,
    sender: mpsc::UnboundedSender<install::Progress>,
) -> Result<(), String> {
    let progress = move |progress: install::Progress| {
        sender.unbounded_send(progress).ok();
    };
    let cancel = AtomicBool::new(false);
    match what {
        Operation::Install => install::install(&config, &progress, &cancel),
        Operation::Update => install::update(&config, &progress, &cancel),
        Operation::Delete => install::uninstall(&config),
    }
}

/// Where installed servers live, for the description.
pub(in crate::frame) fn dirs_label() -> String {
    std::env::var_os("FLUX_SERVERS_DIR")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| flux_platform::paths::support_dir().map(|dir| dir.join("servers")))
        .map(|dir| tilde(&dir))
        .unwrap_or_default()
}

/// With the `scenario` feature, `FLUX_SCENARIO_SETTINGS=plugins` (or `plugin:<id>`, `system`…)
/// opens Settings on that section: a scenario can't click the sidebar.
#[cfg(feature = "scenario")]
pub(in crate::frame) fn scenario_section() -> Option<Section> {
    let section = std::env::var("FLUX_SCENARIO_SETTINGS").ok()?;
    parse_section(section)
}
