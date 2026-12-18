//! The Git window: an island under the editor in place of the terminals (⌘9 shows and hides it, as
//! the Git tool window of JetBrains IDEs), with tabs — the Log and the histories of files and lines
//! (`git::log`). A tab can be dragged onto the editor's tab strip (or moved there from its menu) and
//! back. The island's height is shared with the terminal panel (`ui::BottomIslandHeight`).

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_edge;
    pub(super) mod dragged_log_tab;
    pub(super) mod git_window;
    pub(super) mod menu;
    pub(super) mod window_tab;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod dragged_edge;
    pub(super) mod dragged_log_tab;
    pub(super) mod git_window;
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

use implementations::dragged_log_tab::TAB_HEIGHT;
use implementations::window_elements::{resize_handle, tab_face};
use structs::dragged_edge::DraggedEdge;
use structs::menu::Menu;
use structs::window_tab::WindowTab;

pub(crate) use crate::git::api::GitWindowEvent;
