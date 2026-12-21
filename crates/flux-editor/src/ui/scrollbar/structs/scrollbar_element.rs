use std::rc::Rc;

use gpui::Entity;

use crate::Editor;
use crate::model::scrollbar::LineMark;

// --- The element ---

pub(in crate::ui::scrollbar) struct ScrollbarElement {
    pub(in crate::ui::scrollbar) editor: Entity<Editor>,
    /// A host's blocks of this frame (a side of a diff), as marks.
    pub(in crate::ui::scrollbar) blocks: Option<Rc<Vec<LineMark>>>,
}
