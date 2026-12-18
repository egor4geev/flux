//! The launchpad is the tool strip on the left of the window frame. An icon opens and closes the
//! window of its tool (an island or an overlay window); the open one is highlighted. A new tool is
//! a [`Tool`] variant with its icon, label, and action, plus an entry in [`Tool::ALL`]. Plugins'
//! tool windows (stage 8) come from the window's plugins and sit above Notifications: they live in
//! the same island on the right. A plugin's window of the left island (API 0.5) sits after the
//! tools at the top, as it takes the tree's place; a plugin's mark (`ui.set-badge`) is a count in
//! its icon's corner, as Commit's.
//!
//! Claude's icon is a toggle of its own ([`ToggleClaude`]): the console shows in the left island or,
//! when shown, goes, whatever has the focus; ⌘Esc, which its tooltip shows, goes by the focus
//! (part 10.1, «Пульт Claude»).

/// The enums, one per file.
mod enums {
    pub(super) mod tool;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod buttons;
    pub(super) mod strip;
    mod tool;
}

pub(crate) use enums::tool::Tool;
use implementations::buttons::{BUTTON_SIZE, plugin_tool_button, tool_button};
pub(crate) use implementations::strip::{
    ToggleClaude, ToggleCommit, ToggleTerminal, WIDTH, render,
};
