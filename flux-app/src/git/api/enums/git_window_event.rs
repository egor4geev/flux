//! Tabs of the Git window: one dropped on its strip, or the last one gone.

use gpui::Entity;

use crate::git::log::GitLogView;

#[derive(Debug, Clone)]
pub enum GitWindowEvent {
    /// A tab from the editor area was dropped on the strip at `index`: the window takes it out of
    /// the editor tabs and gives it to [`GitWindow::add_view`].
    ///
    /// [`GitWindow::add_view`]: crate::git::window::GitWindow::add_view
    MoveToPanel {
        view: Entity<GitLogView>,
        index: usize,
    },
    /// The last tab left: the window hides the island.
    Empty,
}
