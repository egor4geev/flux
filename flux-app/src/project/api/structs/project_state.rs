//! The saved layout and tabs of a project window.

use crate::debug::api::SavedDebug;
use crate::project::api::{
    AreaWidths, LeftIsland, RightIsland, SavedChatPlace, SavedDiff, SavedPluginTab, SavedTab,
    SavedWindow, TabArea,
};
use crate::project::state::SavedBounds;

/// A project's window as it was left.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectState {
    /// The documents open in tabs, in order (files only: terminals and chats aren't here).
    pub tabs: Vec<SavedTab>,
    /// The changes of files open in tabs.
    pub diffs: Vec<SavedDiff>,
    /// The active one among `tabs`.
    pub active: Option<usize>,
    /// The area that had the keyboard last; new tabs open in it.
    pub focused_area: TabArea,
    pub area_widths: AreaWidths,
    /// Where the chats stand: those out of the center or in sight in their area.
    pub chats: Vec<SavedChatPlace>,
    pub left: LeftIsland,
    /// The plugin's window of [`LeftIsland::Plugin`].
    pub left_plugin: Option<SavedWindow>,
    /// The tabs of plugins' windows with tabs (API 0.5): the plugin fills them again as they come
    /// into sight.
    pub plugin_tabs: Vec<SavedPluginTab>,
    /// The terminal panel was shown.
    pub terminal: bool,
    /// The Problems panel was shown.
    pub problems: bool,
    /// The tool window in the island on the right.
    pub right: Option<RightIsland>,
    pub debug: SavedDebug,
    /// The window's frame.
    pub bounds: Option<SavedBounds>,
}
