use gpui::{Entity, SharedString};

use crate::Editor;

/// A file tab being dragged along the tab strip: it is also the label next to the pointer.
#[derive(Clone)]
pub struct DraggedEditorTab {
    pub editor: Entity<Editor>,
    pub name: SharedString,
}
