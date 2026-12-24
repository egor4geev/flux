//! What the Git window asks of the workspace: to take a tab dropped on its strip, to show the tabs
//! in another place, to hide it.

use gpui::Entity;

use crate::log::GitLogView;

#[derive(Debug, Clone)]
pub enum GitWindowEvent {
    /// A tab from the editor area was dropped on the strip at `index`: the window takes it out of
    /// the editor tabs and gives it to [`GitWindow::add_view`].
    ///
    /// [`GitWindow::add_view`]: crate::window::GitWindow::add_view
    MoveToPanel {
        view: Entity<GitLogView>,
        index: usize,
    },
    /// Into the big window, and back under the editor.
    Enlarge,
    Dock,
    /// The last tab left: the window hides the island.
    Empty,
}
