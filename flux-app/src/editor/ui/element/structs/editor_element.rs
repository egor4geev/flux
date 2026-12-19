use gpui::Entity;

use crate::editor::Editor;

pub struct EditorElement {
    pub(in crate::editor::ui::element) editor: Entity<Editor>,
}
