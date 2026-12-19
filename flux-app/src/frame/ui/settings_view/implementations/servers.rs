use flux_platform::paths::tilde;
use gpui::{App, Entity};

use crate::editor::lsp;
use crate::frame::ui::settings_view::ServerRow;
use crate::plugins::PluginStore;

/// The rows of Settings → Language Servers: the servers of the turned-on language plugins, each
/// with its plugin's name.
pub(in crate::frame::ui::settings_view) fn server_rows(
    plugins: &Entity<PluginStore>,
    cx: &App,
) -> Vec<ServerRow> {
    let store = plugins.read(cx);
    crate::base::contributions::servers(cx)
        .into_iter()
        .map(|config| {
            let plugin = crate::base::contributions::server_plugin(&config.name, cx)
                .map(|id| match store.plugin(&id) {
                    Some(plugin) => plugin.name().to_string(),
                    None => id,
                })
                .unwrap_or_default();
            ServerRow {
                effective: lsp::settings::effective(&config, cx),
                config,
                plugin: plugin.into(),
                source: None,
                installable: Ok(()),
            }
        })
        .collect()
}

/// Where installed servers live, for the description.
pub(in crate::frame::ui::settings_view) fn dirs_label() -> String {
    std::env::var_os("FLUX_SERVERS_DIR")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| flux_platform::paths::support_dir().map(|dir| dir.join("servers")))
        .map(|dir| tilde(&dir))
        .unwrap_or_default()
}
