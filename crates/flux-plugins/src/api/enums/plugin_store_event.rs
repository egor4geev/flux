//! What the window's plugins tell the window.

use std::path::PathBuf;
use std::sync::Arc;

use flux_plugin::runtime::HostCall;

use crate::api::ToolKey;

pub enum PluginStoreEvent {
    /// Plugins were turned on or off, installed or removed, their tool windows changed: the
    /// launchpad, the palette and Settings follow.
    Changed,
    /// A plugin's call that needs the window: a question, a document.
    Call {
        plugin: Arc<str>,
        call: HostCall,
    },
    /// A plugin asks to show or to hide its tool window.
    ShowToolWindow(ToolKey),
    HideToolWindow(ToolKey),
    /// Plugins published problems of these files (canonical paths), or took them back.
    ProblemsChanged(Vec<PathBuf>),
    /// `ui.open-tab` (API 0.5): the tab opens, or comes forward; `focus` — it takes the keyboard.
    OpenTab {
        key: ToolKey,
        focus: bool,
    },
    /// A plugin stopped — turned off, reloaded, removed, or by itself: the window forgets its
    /// terminals (their tabs stay, the user's) and closes its proposals (part 8.2).
    PluginStopped(Arc<str>),
}
