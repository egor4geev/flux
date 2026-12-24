//! The terminal panel: an island under the editor with terminal tabs (⌥F12 shows and hides it, ⌘T
//! opens a new terminal). Each tab is a [`TerminalGroup`]; a tab dragged onto the editor's tab
//! strip moves there, and back.
//!
//! The header holds the tabs: a click activates, a double click renames, a middle click or ✕
//! closes (asking first if a command runs in the tab), the right button opens the tab's menu, and
//! a tab can be dragged — along the strip to reorder, or onto the editor's strip. On the right:
//! find in the output, split the active tab, clear, and hide the panel. The panel's height follows
//! a handle in the gap above the island. A terminal that didn't start leaves a card with the reason.
//!
//! [`TerminalGroup`]: crate::TerminalGroup

/// The structs, one per file.
mod structs {
    pub(super) mod menu;
    pub(super) mod panel_tab;
    pub(super) mod terminal_panel;
}
/// The code: the methods and trait impls of the types above (named as their files), the drawing of the header and of
/// a tab.
mod implementations {
    mod header;
    pub(super) mod tab;
    pub(super) mod terminal_panel;
}

use implementations::tab::{TAB_RADIUS, tab_face};
use structs::menu::Menu;
use structs::panel_tab::PanelTab;
pub use structs::terminal_panel::TerminalPanel;
