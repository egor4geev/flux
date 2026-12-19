//! The terminal panel: an island under the editor with terminal tabs (⌥F12 shows and hides it, ⌘T
//! opens a new terminal). Each tab is a [`TerminalGroup`]; a tab dragged onto the editor's tab
//! strip moves there, and back.
//!
//! The header is a strip of tab pills, like the editor's: a click activates, a middle click or ×
//! closes (asking first if a command runs in the tab), the right button opens the tab's menu, and
//! a pill can be dragged — along the strip to reorder, or onto the editor's strip. On the right:
//! split the active tab, and hide the panel. The panel's height follows a handle in the gap above
//! the island.
//!
//! [`TerminalGroup`]: crate::terminal::TerminalGroup

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_edge;
    pub(super) mod menu;
    pub(super) mod panel_tab;
    pub(super) mod terminal_panel;
}
/// The code: the methods and trait impls of the types above (named as their files), the tabs'
/// labels, and the resize handle.
mod implementations {
    mod dragged_edge;
    pub(super) mod resize_handle;
    pub(super) mod tab_labels;
    pub(super) mod terminal_panel;
}

use implementations::resize_handle::resize_handle;
use implementations::tab_labels::{directory_name, tab_face};
use implementations::terminal_panel::TAB_LABEL_MAX_CHARS;
use structs::dragged_edge::DraggedEdge;
use structs::menu::Menu;
use structs::panel_tab::PanelTab;
pub(crate) use structs::terminal_panel::TerminalPanel;
