use gpui::Entity;

use crate::Editor;

pub struct EditorElement {
    pub(in crate::ui::element) editor: Entity<Editor>,
}
