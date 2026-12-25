//! A plugin tab to reopen.

use crate::project::api::{SavedWindow, TabArea};

/// A tab of a plugin's window with tabs (API 0.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPluginTab {
    /// The plugin's id and the tab's window, `<window>/<key>`.
    pub window: SavedWindow,
    /// As the plugin last titled it: the tab shows it until the plugin fills it.
    pub title: String,
    /// Its place among the saved tabs (the documents' and these).
    pub index: usize,
    /// It was the active tab.
    pub active: bool,
    /// The area of tabs it stands in.
    pub area: TabArea,
    /// It is the tab in sight in its area.
    pub shown: bool,
    /// It is pinned: first in its strip.
    pub pinned: bool,
}
