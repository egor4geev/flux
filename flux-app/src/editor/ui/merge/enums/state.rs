use gpui::SharedString;

use crate::editor::ui::merge::Panes;

/// What the tab shows.
pub(in crate::editor::ui::merge) enum State {
    /// The versions are being read.
    Loading,
    /// Nothing to merge here: why.
    Note(SharedString),
    /// One side deleted the file, or it is binary: only a whole side can be taken.
    OneSided(SharedString),
    Ready(Box<Panes>),
}
