use std::rc::Rc;

use gpui::Entity;

use crate::editor::Editor;
use crate::editor::model::scrollbar::LineMark;

// --- The element ---

pub(in crate::editor::ui::scrollbar) struct ScrollbarElement {
    pub(in crate::editor::ui::scrollbar) editor: Entity<Editor>,
    /// A host's blocks of this frame (a side of a diff), as marks.
    pub(in crate::editor::ui::scrollbar) blocks: Option<Rc<Vec<LineMark>>>,
}
