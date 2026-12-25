use serde::Deserialize;

use crate::api::ToolWindowLocation;

/// A tool window in the island on the right, opened by its icon in the launchpad — or, API 0.3,
/// a tab among the editor's tabs (`location = "editor"`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ToolWindowSpec {
    pub id: String,
    pub title: String,
    /// A monochrome 16×16 SVG in the plugin's folder; a puzzle piece by default.
    pub icon: Option<String>,
    /// A default shortcut that opens and closes the window.
    pub keys: Option<String>,
    /// Where the window opens (API 0.3).
    #[serde(default)]
    pub location: ToolWindowLocation,
    /// A tab per key (API 0.5, `location = "editor"` only): `ui.open-tab(<id>, <key>, …)` opens
    /// the tab `<id>/<key>` — a chat. The palette and the keys don't open such a window.
    #[serde(default)]
    pub tabs: bool,
    /// The width of a large window in points (API 0.12, `location = "window"` only), the room of
    /// the Flux window at most.
    pub width: Option<u32>,
    /// Its height, the header included.
    pub height: Option<u32>,
}
