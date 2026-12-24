//! The Git window: an island under the editor in place of the terminals (⌘9 shows and hides it, as
//! the Git tool window of JetBrains IDEs), with tabs — the Log and the histories of files and lines
//! (`git::log`). A tab can be dragged onto the editor's tab strip (or moved there from its menu) and
//! back. The island's height is shared with the terminal panel (`ui::BottomIslandHeight`).
//!
//! The same tabs open in a big window over the workspace ([`LogWindow`]): the views are the island's
//! own, so their filters, selection and scrolling are the same in both places.

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_log_tab;
    pub(super) mod git_window;
    pub(super) mod log_window;
    pub(super) mod menu;
    pub(super) mod window_tab;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod dragged_log_tab;
    pub(super) mod git_window;
    pub(super) mod log_window;
    pub(super) mod window_elements;
    pub(super) mod window_keys;
}

pub use implementations::window_keys::CloseTab;
pub use implementations::window_keys::HideWindow;
pub use implementations::window_keys::MoveToEditor;
pub use implementations::window_keys::MoveToPanel;
pub use implementations::window_keys::init;
pub use structs::dragged_log_tab::DraggedLogTab;
pub use structs::git_window::GitWindow;
pub use structs::log_window::LogWindow;

use implementations::dragged_log_tab::TAB_HEIGHT;
use implementations::window_elements::{tab_face, tab_icon};
use implementations::window_keys::Close;
use structs::menu::Menu;
use structs::window_tab::WindowTab;

pub use crate::api::GitWindowEvent;
