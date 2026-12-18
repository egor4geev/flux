use gpui::{Entity, SharedString};

use crate::editor::Editor;

/// A file tab being dragged along the tab strip: it is also the label next to the pointer.
#[derive(Clone)]
pub(crate) struct DraggedEditorTab {
    pub(crate) editor: Entity<Editor>,
    pub(in crate::workspace) name: SharedString,
}
