use gpui::EntityId;

use crate::base::tab_strip::Face;

/// A tab being dragged that nothing outside the areas takes: a diff, a merge, a picture, a plugin's
/// window. It is also the label next to the pointer.
#[derive(Clone)]
pub(in crate::workspace) struct DraggedTab {
    pub(in crate::workspace) id: EntityId,
    /// The tab as its strip shows it.
    pub(in crate::workspace) face: Face,
}
