//! What the Plugins page of Settings asks the window for.

use gpui::SharedString;

pub enum PluginManagerEvent {
    /// «Settings» of a plugin: its page in Settings.
    OpenSettings(SharedString),
}
