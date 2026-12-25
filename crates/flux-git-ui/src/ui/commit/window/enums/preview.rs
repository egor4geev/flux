use gpui::{Entity, SharedString};

use crate::Change;
use flux_editor::diff_view::DiffView;

/// What the right half of the window shows.
pub(in crate::ui::commit::window) enum Preview {
    /// No file is chosen.
    Nothing,
    /// The file's name: it can't be compared until the conflict is resolved.
    Conflict(SharedString),
    /// The file is being read.
    Reading(Change),
    Diff(Entity<DiffView>),
}
