use std::sync::Arc;

use gpui::SharedString;

/// A plugin's tool as a session's server lists it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PluginTool {
    /// The name in the server: "fluxgram_read_chat".
    pub name: String,
    pub plugin: Arc<str>,
    /// The manifest's name: "read_chat".
    pub tool: String,
    /// The manifest's title in the interface language: the step in the chat.
    pub title: SharedString,
    /// The plugin's name in the interface language: a group of its steps, the card.
    pub plugin_name: SharedString,
    /// The plugin's icon (an asset path); none — the default.
    pub icon: Option<SharedString>,
    /// Manifest `write = true` flag.
    pub write: bool,
    /// Optional target argument name (`target-arg` in manifest, API 0.8), e.g. `"chat"`, `"key"`.
    pub target_arg: Option<String>,
    /// Whether the tool's output can contain text authored by other people (`foreign-text`, API 0.8).
    pub foreign_text: bool,
    /// True when calls route to the plugin's app-wide `InstanceRole::Service` (API ≥ 0.8).
    pub use_service: bool,
}
