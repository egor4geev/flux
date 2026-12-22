use flux_lsp::config::ServerConfig;
use flux_lsp::install::Source;
use gpui::SharedString;

pub(in crate::frame::ui::settings_view) struct ServerRow {
    pub(in crate::frame::ui::settings_view) config: ServerConfig,
    /// As the user set it up (`lsp.<server>` in `settings.json`): their own command is the one
    /// looked for; `None` — turned off.
    pub(in crate::frame::ui::settings_view) effective: Option<ServerConfig>,
    /// The language plugin that brings it, by its name in the interface language.
    pub(in crate::frame::ui::settings_view) plugin: SharedString,
    /// Where it comes from; `None` until the background check is done.
    pub(in crate::frame::ui::settings_view) source: Option<Source>,
    /// Whether Flux can install it here.
    pub(in crate::frame::ui::settings_view) installable: Result<(), String>,
}
